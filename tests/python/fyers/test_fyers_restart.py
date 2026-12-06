import json
from datetime import timedelta

from fyers_wide import MASTERS, TODAY, world
from tools.fyers.backfill import Backfill
from tools.fyers.client import FyersClient
from tools.fyers.credentials import Token
from tools.fyers.ladder import STEPS
from tools.fyers.rawstore import Raw

TOKEN = Token("SPXXXXE7-100", "eyJ.access", None, None)
OPTION = "NSE:NIFTY26D0125000CE"
OPTION_COVER = (
    "_coverage/option/NSE_NIFTY50-INDEX/2026-12-01/NSE_NIFTY26D0125000CE.json"
)


class Plain:
    suffix = ""

    def compress(self, data):
        return data

    def decompress(self, data):
        return data


class Direct:
    def run(self, call):
        return call()


class Counting(Raw):
    def __init__(self, out, codec):
        super().__init__(out, codec)
        self.read = []

    def text(self, key):
        found = super().text(key)
        if found is not None:
            self.read.append(key)
        return found


def backfill(wide, out, today=TODAY, steps=STEPS[:1], parsers=1):
    raw = Counting(out, Plain())
    client = FyersClient(wide.send, TOKEN, Direct())
    job = Backfill(client, raw, out, MASTERS, lambda line: None, parsers=parsers)
    return job.run((1,), steps, today), raw


def answers(raw):
    return [key for key in raw.read if not key.startswith("lists/")]


def test_a_restart_over_covered_instruments_reads_none_of_their_answers(tmp_path):
    backfill(world(), tmp_path)
    again = world()
    summary, raw = backfill(again, tmp_path)
    assert answers(raw) == []
    assert [q["symbol"] for _, q in again.calls] == ["NSE:INDIAVIX-INDEX"]
    records = list((tmp_path / "_coverage").rglob("*.json"))
    assert summary.covered + summary.failed == len(records)
    assert summary.reused == len(raw.read) > 0


def test_an_instrument_without_coverage_is_walked_from_its_kept_answers(tmp_path):
    backfill(world(), tmp_path)
    record = tmp_path / OPTION_COVER
    before = json.loads(record.read_text())
    record.unlink()
    again = world()
    _, raw = backfill(again, tmp_path)
    assert any(f"/{OPTION}/" in key for key in answers(raw))
    assert all(f"/{OPTION}/" in key or "INDEX/" in key for key in answers(raw))
    assert [q["symbol"] for _, q in again.calls] == ["NSE:INDIAVIX-INDEX"]
    assert json.loads(record.read_text()) == before


def test_a_live_instrument_covered_on_an_earlier_run_date_is_walked_again(tmp_path):
    backfill(world(), tmp_path)
    later = world()
    backfill(later, tmp_path, TODAY + timedelta(days=1))
    live = {q["symbol"] for path, q in later.calls if path == "/data/history"}
    assert "NSE:NIFTY50-INDEX" in live


def test_coverage_of_the_finest_step_alone_leaves_the_coarser_steps_to_ask(tmp_path):
    backfill(world(), tmp_path)
    coarser = world()
    backfill(coarser, tmp_path, steps=STEPS)
    resolutions = {q["resolution"] for _, q in coarser.calls if "resolution" in q}
    assert resolutions - {"1"}


def test_a_walk_fyers_refused_part_way_is_walked_again(tmp_path):
    backfill(world(), tmp_path)
    record = tmp_path / OPTION_COVER
    refused = json.loads(record.read_text())
    refused["steps"][0]["stopped"] = "refused"
    record.write_text(json.dumps(refused))
    _, raw = backfill(world(), tmp_path)
    assert any(f"/{OPTION}/" in key for key in answers(raw))


def refused_part_way(out):
    record = out / OPTION_COVER
    refused = json.loads(record.read_text())
    refused["steps"][0]["stopped"] = "refused"
    record.write_text(json.dumps(refused))


def test_parser_processes_walk_the_kept_answers_to_the_same_result(tmp_path):
    found = []
    for parsers in (1, 3):
        out = tmp_path / str(parsers)
        backfill(world(), out)
        refused_part_way(out)
        again = world()
        summary, _ = backfill(again, out, parsers=parsers)
        records = {
            str(path.relative_to(out)): path.read_text()
            for path in sorted((out / "_coverage").rglob("*.json"))
        }
        found.append((summary, again.calls, records))
    assert found[0] == found[1]
    assert found[1][0].reused > 0


def test_an_answer_a_parser_cannot_read_is_read_in_the_worker_as_before(tmp_path):
    raised = []
    for parsers in (1, 3):
        out = tmp_path / str(parsers)
        backfill(world(), out)
        refused_part_way(out)
        kept = Raw(out, Plain()).done
        key = next(k for k in kept if f"/{OPTION}/" in k)
        (out / "_raw" / kept[key]["file"]).write_text('{"s": "ok", "candles": [[1,')
        try:
            backfill(world(), out, parsers=parsers)
        except ValueError as error:
            raised.append(type(error))
    assert raised == [json.JSONDecodeError, json.JSONDecodeError]

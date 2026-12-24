import json
import subprocess
import sys
from datetime import date
from pathlib import Path

import pytest
from test_fyers_rawstore import Plain
from tools.fyers import checkpoints
from tools.fyers.checkpoints import Checkpoints
from tools.fyers.files import append_line
from tools.fyers.greeks import greekless, re_ask_windows
from tools.fyers.kept import KeptPlaces, kept_index
from tools.fyers.ladder import STEPS
from tools.fyers.rawstore import Raw
from tools.fyers.topup import held_until, reaches

CHECKOUT = Path(__file__).resolve().parents[3]
MINUTE = STEPS[0]
SPOT = "1MIN/history/NSE:SBIN-EQ/{0}-{0}"
OPTION = "1MIN/{0}/NSE:SBIN-EQ/2026-12-29/NSE:SBIN26DEC{1}CE/{2}-{2}"


def entry(key, candles=1, s="ok", file=None):
    return {"key": key, "file": file or f"{key}.json", "s": s, "candles": candles}


def written(out, lines):
    log = out / "_state" / "checkpoints.jsonl"
    log.parent.mkdir(parents=True, exist_ok=True)
    log.write_bytes(b"".join(lines))
    return log


def line(value):
    return json.dumps(value).encode() + b"\n"


def as_a_dict(log):
    found = {}
    for text in log.read_text().splitlines():
        try:
            value = json.loads(text)
        except json.JSONDecodeError:
            continue
        if isinstance(value, dict) and "key" in value and "file" in value:
            found[value["key"]] = value
    return found


def test_the_store_reads_a_log_as_a_dict_of_its_entries_did(tmp_path):
    keys = [SPOT.format(n) for n in range(40)]
    lines = [line(entry(key, n)) for n, key in enumerate(keys)]
    lines[5:5] = [b'{"key": "torn", "fi\n', b"[1]\n", b"\n", line({"key": "no file"})]
    lines += [line(entry(keys[3], 300)), line(entry(keys[7], 70))]
    lines += [line(entry(keys[3], 301, s="no_data", file="else/where.json"))]
    log = written(tmp_path, [*lines, b'{"key": "last", "file": "x"'])
    expected = as_a_dict(log)

    kept = Raw(tmp_path, Plain()).done

    assert list(kept.values()) == list(expected.values())
    assert list(kept) == list(expected)
    assert (len(kept), len(kept.values())) == (len(expected), len(expected))
    assert {key: kept[key] for key in expected} == expected
    assert kept[keys[3]]["candles"] == 301
    assert "torn" not in kept and kept.get("last") is None


@pytest.fixture
def clashing(monkeypatch):
    monkeypatch.setattr(checkpoints, "hash", lambda key: len(key) % 3, raising=False)


def test_keys_whose_hashes_clash_are_each_kept_and_found(tmp_path, clashing):
    keys = [f"lists/expiries/X{'x' * (n % 7)}{n}/1" for n in range(30)]
    lines = [line(entry(key, n)) for n, key in enumerate(keys)]
    lines += [line(entry(keys[n], 100 + n)) for n in (4, 9, 4)]
    expected = as_a_dict(written(tmp_path, lines))

    raw = Raw(tmp_path, Plain())

    assert list(raw.entries()) == list(expected.values())
    assert len(raw.done) == len(expected) == 30
    assert {key: raw.done[key] for key in keys} == expected
    assert raw.status("lists/expiries/none/1") is None
    for key in ("a/new", "a/newer", keys[2], "a/new"):
        raw.keep(key, key, "ok", 7)
        expected[key] = json.loads(raw.log.read_text().splitlines()[-1])
    assert list(raw.entries()) == list(expected.values())
    assert {key: raw.text(key) for key in ("a/new", "a/newer")} == {
        "a/new": "a/new",
        "a/newer": "a/newer",
    }
    assert len(raw.done) == len(expected)
    later = Raw(tmp_path, Plain())
    assert dict(later.done.items()) == expected


def test_an_answer_kept_beside_one_whose_hash_it_shares_hides_neither(
    tmp_path, clashing
):
    raw = Raw(tmp_path, Plain())
    for key in ("a/b", "c/d", "a/b"):
        raw.keep(key, f"of {key}", "ok", 1)
    assert [raw.text("a/b"), raw.text("c/d")] == ["of a/b", "of c/d"]
    assert (list(raw.done), len(raw.done)) == (["a/b", "c/d"], 2)


def test_a_whole_last_line_without_its_newline_counts_and_stays_whole(tmp_path):
    log = written(tmp_path, [line(entry("a/b")), line(entry("a/c")).rstrip()])
    kept = Checkpoints(log)
    append_line(log, entry("a/d"))
    assert list(kept) == ["a/b", "a/c"]
    assert kept["a/c"] == entry("a/c")


def test_lines_another_process_adds_are_not_seen_and_ones_kept_here_are(tmp_path):
    written(tmp_path, [line(entry("x/a", 1)), line(entry("x/b", 1))])
    raw, other = Raw(tmp_path, Plain()), Raw(tmp_path, Plain())
    assert len(raw.entries()) == len(other.entries()) == 2
    other.keep("x/other", "{}", "ok", 5)
    raw.keep("x/mine", "{}", "ok", 6)
    other.keep("x/b", "{}", "ok", 50)
    raw.keep("x/a", "{}", "ok", 60)

    kept = [(e["key"], e["candles"]) for e in raw.entries()]

    assert kept == [("x/a", 60), ("x/b", 1), ("x/mine", 6)]
    assert raw.status("x/other") is None and raw.text("x/mine") == "{}"
    later = Raw(tmp_path, Plain())
    assert [(e["key"], e["candles"]) for e in later.entries()] == [
        ("x/a", 60),
        ("x/b", 50),
        ("x/other", 5),
        ("x/mine", 6),
    ]


def test_a_line_torn_as_the_log_is_read_is_not_an_entry_once_it_is_whole(tmp_path):
    whole = line(entry("x/b"))
    log = written(tmp_path, [line(entry("x/a")), whole[:20]])
    kept = Checkpoints(log)
    with log.open("ab") as writer:
        writer.write(whole[20:])
    assert list(kept) == ["x/a"]
    assert "x/b" not in kept


def test_a_store_with_no_log_yet_finds_what_it_keeps(tmp_path):
    raw = Raw(tmp_path, Plain())
    assert (list(raw.entries()), raw.text("x/a")) == ([], None)
    raw.keep("x/a", "one", "ok", 1)
    raw.keep("x/a", "two", "ok", 2)
    assert raw.text("x/a") == "two"
    assert [e["candles"] for e in raw.entries()] == [2]


def test_a_step_s_answers_are_found_by_owner_in_the_order_they_were_first_kept(
    tmp_path,
):
    keys = [
        OPTION.format("expired", 600, 9),
        SPOT.format(1),
        OPTION.format("expired-greeks", 610, 9),
        "1DAY/history/NSE:SBIN-EQ/1-1",
        "1MIN/history/NSE:TCS-EQ/1-1",
        SPOT.format(2),
    ]
    again = line(entry(keys[0], 9))
    written(tmp_path, [*(line(entry(key)) for key in keys), again])
    raw = Raw(tmp_path, Plain())

    found = [item for _, item in KeptPlaces(raw, MINUTE).owned(["NSE:SBIN-EQ"])]

    wanted = [k for k in kept_index(raw, MINUTE) if "TCS" not in k.key]
    assert found == wanted
    assert [item.key for item in found] == [keys[0], keys[1], keys[2], keys[5]]


def test_the_expiry_lists_of_one_underlying_are_found_alone(tmp_path):
    keys = [
        "lists/expiries/NSE:SBIN-EQ/2024-01-01_2025-01-01",
        "lists/expiries/NSE:SBI-EQ/2024-01-01_2025-01-01",
        "lists/contracts/NSE:SBIN-EQ/2026-12-29",
    ]
    written(tmp_path, [line(entry(key)) for key in keys])
    raw = Raw(tmp_path, Plain())
    later = "lists/expiries/NSE:SBIN-EQ/2025-01-02_2026-01-01"
    raw.keep(later, "{}", "ok", 1)
    assert [e["key"] for e in raw.expiry_lists("NSE:SBIN-EQ")] == [keys[0], later]


def test_a_series_asked_with_greeks_does_not_wait_for_them(tmp_path):
    plain = [
        OPTION.format("expired", strike, n) for strike in (600, 610) for n in (1, 2)
    ]
    greeks = OPTION.format("expired-greeks", 610, 1)
    written(tmp_path, [line(entry(key)) for key in [*plain, greeks]])
    raw = Raw(tmp_path, Plain())
    assert greekless(raw) == {("NSE:SBIN-EQ/2026-12-29", "NSE:SBIN26DEC600CE")}
    assert re_ask_windows(raw) == 2
    alone = tmp_path / "alone"
    written(alone, [line(entry(greeks))])
    assert greekless(Raw(alone, Plain())) == frozenset()


def test_a_top_up_holds_the_series_that_can_change_what_it_asks(tmp_path):
    old = "1MIN/expired/NSE:X-EQ/2026-11-24/NSE:X26NOV1CE/1-2"
    keys = [old, SPOT.format(5), OPTION.format("expired", 600, 7)]
    written(tmp_path, [line(entry(key)) for key in keys])
    held = held_until(Raw(tmp_path, Plain()), reaches(date(2026, 12, 2)))
    assert held == {
        ("", None, "NSE:SBIN-EQ"): 5,
        ("NSE:SBIN-EQ", date(2026, 12, 29), "NSE:SBIN26DEC600CE"): 7,
    }


LINES = 300_000
MEASURED = """
import sys
from pathlib import Path
sys.path[:0] = {paths!r}
from test_fyers_rawstore import Plain
from tools.fyers.kept import KeptPlaces
from tools.fyers.ladder import STEPS
from tools.fyers.rawstore import Raw

def peak():
    status = Path("/proc/self/status").read_text()
    return int(status.split("VmHWM:")[1].split()[0])

before = peak()
raw = Raw(Path({out!r}), Plain())
{work}
print(peak() - before)
"""


@pytest.mark.skipif(not Path("/proc/self/status").is_file(), reason="needs /proc")
@pytest.mark.parametrize(
    "work",
    [
        "assert raw.status('1MIN/history/none') is None",
        "assert sum(1 for _ in raw.entries()) == 300_000",
        "KeptPlaces(raw, STEPS[0])",
    ],
)
def test_the_store_holds_few_bytes_for_each_line_of_its_log(tmp_path, work):
    log = tmp_path / "_state" / "checkpoints.jsonl"
    log.parent.mkdir(parents=True)
    with log.open("wb") as lines:
        for n in range(LINES):
            lines.write(line(entry(OPTION.format("expired-greeks", n % 900, n))))
    paths = [str(CHECKOUT), str(Path(__file__).parent)]
    script = MEASURED.format(paths=paths, out=str(tmp_path), work=work)

    ran = subprocess.run(
        [sys.executable, "-c", script], capture_output=True, text=True, check=True
    )

    held = int(ran.stdout) * 1024
    assert held < 80 * LINES, f"{held / LINES:.0f} bytes a line"

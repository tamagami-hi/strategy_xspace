import gzip
import json
import tracemalloc
from dataclasses import replace
from datetime import datetime
from pathlib import Path

from fyers_synthetic import SMALL, write_world
from test_fyers_progress import Plain
from tools.fyers.ist import IST
from tools.fyers.progress_days import Progress
from tools.fyers.progress_index import Tail

NOW = datetime(2026, 12, 7, 21, 0, tzinfo=IST)
GOLDEN = Path(__file__).with_name("progress_synthetic.json.gz")
MIDDLE = replace(SMALL, stocks=20, expiries=30, strikes=13, gaps=30_000, odd=0.04)
HELD_PER_CHECKPOINT = 400


def page(out) -> dict:
    return json.loads(json.dumps(Progress(out, Plain).snapshot(NOW)))


def test_the_page_over_synthetic_logs_is_what_it_was_before_the_logs_streamed(
    tmp_path,
):
    golden = json.loads(gzip.decompress(GOLDEN.read_bytes()))
    assert page(write_world(tmp_path, SMALL)) == golden


def test_a_tail_parses_each_line_only_as_it_is_read(tmp_path):
    lines = [json.dumps({"key": f"1MIN/history/X/{n}-{n}"}) + "\n" for n in range(9)]
    log = tmp_path / "checkpoints.jsonl"
    log.write_text("".join(lines) + '{"key": "unfinished')
    tail = Tail(log)
    first = next(iter(tail.new()))
    assert first["key"] == "1MIN/history/X/0-0"
    assert tail.offset == len(lines[0])
    rest = [f"1MIN/history/X/{n}-{n}" for n in range(1, 9)]
    assert [e["key"] for e in tail.new()] == rest
    assert tail.offset == sum(len(line) for line in lines)


def test_the_index_holds_far_less_than_a_parsed_entry_per_checkpoint(tmp_path):
    out = write_world(tmp_path, MIDDLE)
    with (out / "_state" / "checkpoints.jsonl").open("rb") as log:
        checkpoints = sum(1 for _ in log)
    progress = Progress(out, Plain)
    tracemalloc.start()
    try:
        progress.index.refresh()
        _, peak = tracemalloc.get_traced_memory()
    finally:
        tracemalloc.stop()
    assert checkpoints > 25_000
    assert peak < HELD_PER_CHECKPOINT * checkpoints

import json

import pytest
from tools.fyers.rawstore import Raw, RawError, Zstd, relative


class Plain:
    suffix = ".plain"

    def compress(self, data: bytes) -> bytes:
        return b"P" + data

    def decompress(self, data: bytes) -> bytes:
        assert data[:1] == b"P"
        return data[1:]


KEY = "1MIN/history/NSE:SBIN-EQ/1788201000-1796831999"
TEXT = '{"s":"ok","candles":[[1788240600,1,1,1,1,0]]}'


def test_an_answer_is_kept_as_received_and_found_by_a_later_run(tmp_path):
    Raw(tmp_path, Plain()).keep(KEY, TEXT, "ok", 1)
    later = Raw(tmp_path, Plain())
    assert later.text(KEY) == TEXT
    file = tmp_path / "_raw/1MIN/history/NSE_SBIN-EQ/1788201000-1796831999.json.plain"
    assert file.read_bytes() == b"P" + TEXT.encode()


def test_the_checkpoint_log_lives_in_state(tmp_path):
    Raw(tmp_path, Plain()).keep(KEY, TEXT, "ok", 1)
    (line,) = (tmp_path / "_state/checkpoints.jsonl").read_text().splitlines()
    assert json.loads(line) == {
        "key": KEY,
        "file": "1MIN/history/NSE_SBIN-EQ/1788201000-1796831999.json.plain",
        "s": "ok",
        "candles": 1,
    }


def test_an_answer_whose_file_is_gone_is_not_found(tmp_path):
    raw = Raw(tmp_path, Plain())
    raw.keep(KEY, TEXT, "ok", 1)
    raw.path(KEY).unlink()
    assert Raw(tmp_path, Plain()).text(KEY) is None


@pytest.mark.parametrize("key", ["a/../b", "a//b", "a b", "../x"])
def test_a_key_that_could_leave_the_folder_is_refused(key):
    with pytest.raises(ValueError):
        relative(key, ".json")


def test_a_master_is_kept_compressed_beside_the_answers(tmp_path):
    raw = Raw(tmp_path, Plain())
    path = raw.keep_file("masters/2026-12-03/NSE_FO", ".csv", b"a,b\n")
    assert path == tmp_path / "_raw/masters/2026-12-03/NSE_FO.csv.plain"
    assert raw.read_file(path) == b"a,b\n"


def test_zstd_round_trips_where_python_has_it():
    pytest.importorskip("compression.zstd")
    codec = Zstd()
    assert codec.decompress(codec.compress(TEXT.encode())) == TEXT.encode()


def test_without_compression_zstd_keeping_raw_is_refused(monkeypatch):
    import builtins

    real = builtins.__import__

    def refuse(name, *args, **kwargs):
        if name == "compression":
            raise ImportError(name)
        return real(name, *args, **kwargs)

    monkeypatch.setattr(builtins, "__import__", refuse)
    with pytest.raises(RawError, match="3.14"):
        Zstd()


def test_the_checkpoint_log_is_synced_to_disk_at_most_once_a_second(
    tmp_path, monkeypatch
):
    import os

    synced = []
    real = os.fsync
    monkeypatch.setattr(os, "fsync", lambda fd: synced.append(fd) or real(fd))
    raw = Raw(tmp_path, Plain())
    for n in range(100):
        raw.keep(f"{KEY[:-10]}{n:010d}", TEXT, "ok", 1)
    assert 1 <= len(synced) <= 2
    later = Raw(tmp_path, Plain())
    assert len(later.entries()) == 100


def test_an_entry_written_after_a_torn_line_is_not_glued_to_it(tmp_path):
    from tools.fyers.files import append_line, read_lines

    log = tmp_path / "checkpoints.jsonl"
    log.write_text('{"key": "a"}\n{"key": "b", "fi')
    append_line(log, {"key": "c"})
    assert [entry["key"] for entry in read_lines(log)] == ["a", "c"]


def test_every_colon_in_a_key_becomes_an_underscore_in_its_path():
    key = "1MIN/expired/NSE:NIFTY50-INDEX/2026-12-01/NSE:NIFTY26D0125000CE/1-2"
    assert str(relative(key, ".json")) == (
        "1MIN/expired/NSE_NIFTY50-INDEX/2026-12-01/NSE_NIFTY26D0125000CE/1-2.json"
    )

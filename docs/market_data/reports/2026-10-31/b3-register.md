# B3's registration check on beonedge, 2026-10-31

**Written by the B3 build on 2026-10-31 at 08:5x IST, from runs between 08:32 and 08:48 IST on a Saturday, with tickvault idle.** The whole archive, every index chain day and both matrix folders, was registered by `ssp-app check register` at commit `3037548` from an empty registry, with the market table and the catalogue, and the matrix headers it keyed were read again by tickvault's own readers at `5f62a2f`. Both ran in throwaway containers on `beonedge`, as uid 10001, with the archive mounted read-only and no network; the registry and the market table were written to the container's tmpfs and went with it, and nothing was written to the archive. Never rewritten; a later check gets a report of its own.

## When, and whether tickvault was idle

Saturday 2026-10-31 is no trading day (PRJ-6). Each check, read-only over `ssh -o BatchMode=yes beonedge`, counted the raw `*.bin` files written in the previous 5 minutes under tickvault's live `MARKET_DATA/INDICES`, `INDICES_FnO` and `STOCKS` (`find -mmin -5`) and read the last day file in the archive's `INDICES/NIFTY/`:

| Check | IST | Raw files written in the last 5 min | Last NIFTY day archived |
| --- | --- | --- | --- |
| before shipping the images | 08:32:37 | 0 | 2026-10-30 |
| before the header scan | 08:36:50 | 0 | 2026-10-30 |
| before the registration | 08:36:54 | 0 | 2026-10-30 |
| after the runs | 08:48:24 | 0 | 2026-10-30 |

A first attempt at 08:29 was cut short on `falcon` while it loaded the images (the session that started it ended, so `docker load` exited 255 and both runs found no image). It ran nothing on `beonedge`, removed both images on `falcon`, and left nothing on `beonedge`; the images were built again from the same commit and the whole sequence run once more, detached, under the same lock.

## The machine and the containers

- `beonedge`: x86_64, 8 cores, 14 GiB of memory, 11 GiB available (`uname -m`, `nproc`, `free -g` over ssh).
- Both containers ran `--rm --pull never --user 10001:10001 --network none --read-only --tmpfs /tmp --cap-drop ALL --security-opt no-new-privileges:true`, with the archive mounted at `/data/archive:ro`. The registration had `--cpus 1.5 --memory 1280m`, the header scan `--cpus 1 --memory 512m`.
- `.temp/tracks/beonedge.lock` was held from the first idle check to the last removal (`flock`).

## The images

| Image | From | Size (`falcon`) |
| --- | --- | --- |
| `ssp-app:b3-3037548` | `docker/app.Dockerfile` at `3037548` | 117 MB |
| `ssp-tvheaders:5f62a2f` | `python:3.13-slim-trixie`, numpy 2.5.1, zstandard 0.25.0, and tickvault's `backend/app/__init__.py` and `backend/app/bin_codec/` exported by `git archive 5f62a2f`, with `tvheaders.py` below as its entry point | 220 MB |

`docker save ssp-app:b3-3037548 ssp-tvheaders:5f62a2f | ssh -o BatchMode=yes beonedge docker load` took 252.3 s. Each image was rehearsed on `falcon` over `tests/fixtures/archive/`, `sensex/` and `matrix/` in one root: the image's report equalled `cargo run --release -- check register` with the same flags but for the paths, the times and `peak_rss_kib` (8 source-days, 281 ids, 45 attribute records, the rebuild reproduced, a row for each of the 6 index days), and the header scan read the 3 matrix files.

## The commands

The admin rows file is the seeds of `migrations/0002_seed_costs.sql`, dumped from a throwaway database made from `0001_init.sql` and `0002_seed_costs.sql` on `ssp-test-postgres` and dropped at once: 9 `market_sessions`, 22 `lot_sizes`, 75 `charge_rates` and no `risk_free_rates` row, every one unverified (sha256 `4e259e77…f55c`). With no rate in force, the market rows' ATM IVs are null and their spots, VIX and variances come from the seeded sessions. The image's root is read-only, so the file went in on the container's stdin:

```bash
ssh -o BatchMode=yes beonedge "docker run --rm --pull never --user 10001:10001 --network none --read-only --tmpfs /tmp --cap-drop ALL --security-opt no-new-privileges:true -i --name ssp-check-b3 --cpus 1.5 --memory 1280m -v /srv/data/DATA_DOWNLOADER/ARCHIVE:/data/archive:ro --entrypoint /bin/sh ssp-app:b3-3037548 -c 'cat > /tmp/admin-rows.json && mkdir /tmp/registry /tmp/data && exec ssp-app check register --archive /data/archive --registry /tmp/registry --admin /tmp/admin-rows.json --data /tmp/data'" < admin-rows.json > register.json
ssh -n -o BatchMode=yes beonedge "docker run --rm --pull never --user 10001:10001 --network none --read-only --tmpfs /tmp --cap-drop ALL --security-opt no-new-privileges:true --name ssp-tvheaders-b3 --cpus 1 --memory 512m -v /srv/data/DATA_DOWNLOADER/ARCHIVE:/data/archive:ro ssp-tvheaders:5f62a2f /data/archive" > tvheaders.jsonl
```

Afterwards `docker image rm` of both images on `beonedge` and on `falcon`; on `beonedge`, `docker ps -a --filter name=ssp-check-b3 --filter name=ssp-tvheaders-b3` and `docker image ls --filter 'reference=ssp-*'` printed nothing, and `ssp-placeholder` was untouched (up 41 hours).

## What was found

`check register` exited 0 in 688.9 s of wall time with ssh: **516 source-days on 69 dates registered, 0 already, 0 refused, 0 unclassified**, 390 index chain days, 57 `INDICES_FnO` and 69 `STOCKS` days. It assigned **12,614 ids** in a log of 2,288,578 bytes holding 12,614 key records, 516 day records and 3,522 attribute records, nothing truncated, and **the rebuild check reproduced every record over 516 source-days and 12,614 keys**. Its phases: registration 212.5 s, the rebuild 213.2 s, the market rows and the catalogue the rest; `peak_rss_kib` (`VmHWM`) 74,992. It ignored one entry, the dotfile `STOCKS/.2026-07-24.bin.zst.no_ohoyh.tmp`.

| Kind | Ids |
| --- | --- |
| index spot | 6 |
| India VIX | 1 (`IDX:NSE:INDIAVIX` 2) |
| index option | 10,856 |
| index future | 36 |
| stock | 223 |
| stock future | 1,492 |

**The indices.** `IDX:NSE:BANKNIFTY` is 1 and `IDX:NSE:NIFTY` 408, as A2's chains-only registration had them; the matrices' keys interleave by date, so the later chain ids differ from A2's. Each index's `INDICES_FnO` spot leg took its chain's id (SRC-6).

| Index | Spot id | Option ids | Future ids | Futures, first and last key | Futures' days | Registered chain days | Market rows |
| --- | --- | --- | --- | --- | --- | --- | --- |
| BANKEX | 3454 | 908 | 6 (3,889 to 12,614) | `FUT:BFO:BANKEX:2026-08-27` to `FUT:BFO:BANKEX:2027-01-28` | 57 | 57 | 57 |
| BANKNIFTY | 1 | 1,176 | 6 (3,877 to 11,920) | `FUT:NFO:BANKNIFTY:2026-08-25` to `FUT:NFO:BANKNIFTY:2027-01-25` | 57 | 69 | 69 |
| FINNIFTY | 205 | 1,162 | 6 (3,880 to 11,921) | `FUT:NFO:FINNIFTY:2026-08-25` to `FUT:NFO:FINNIFTY:2027-01-25` | 57 | 69 | 69 |
| MIDCPNIFTY | 3671 | 998 | 6 (3,883 to 11,922) | `FUT:NFO:MIDCPNIFTY:2026-08-25` to `FUT:NFO:MIDCPNIFTY:2027-01-25` | 57 | 57 | 57 |
| NIFTY | 408 | 3,056 | 6 (3,874 to 11,919) | `FUT:NFO:NIFTY:2026-08-25` to `FUT:NFO:NIFTY:2027-01-25` | 57 | 69 | 69 |
| SENSEX | 607 | 3,556 | 6 (3,886 to 12,613) | `FUT:BFO:SENSEX:2026-08-27` to `FUT:BFO:SENSEX:2027-01-28` | 57 | 69 | 69 |

**The stocks.** 223 tradingsymbols over the 69 STOCKS days, from `EQ:NSE:360ONE` (810, first seen 2026-07-23) on; 205 are on all 69 days and the fewest days a stock has is 3. Their futures are 1,492 contracts, 1 to 7 a stock, the highest of them `FUT:NFO:ZYDUSLIFE:2027-01-25` (12,154); the highest id of all, 12,614, is BANKEX's last future. `EQ:NSE:M&M` is 1,291 and its 7 futures run from `FUT:NFO:M&M:2026-07-28` (1,292). Every stock is NSE's.

**The market table:** 390 rows written, none refused, one for every registered index chain day (57 to 69 an underlying, above), and 0 registered days left without one.

**The catalogue** lists 230 underlyings: the 6 indices and India VIX, then the 223 stocks. With the seeds alone, every index but India VIX and every stock can be backtested: a stock's equity leg has its NSE `equity_intraday` charges and `cm` session, and each stock's futures say `no_lot_size`, since no stock lot size is seeded (data-model §2). NIFTY's instruments are its chain's spot (69 days), its `INDICES_FnO` spot (57 days from 2026-08-10, `canonical` false), its options (69 days, 41 of them trusted) and its `INDICES_FnO` futures (57 days).

## The join with tickvault's headers

`tvheaders.py` read the first record of all 126 matrix files with tickvault's `StockBinReader` and `IndexFnoBinReader` (3.7 s), and `compare.py` joined them with the report:

| Check | Holds |
| --- | --- |
| tickvault read every matrix header | yes |
| the catalogue lists every F&O stock the archive holds, and no other | yes |
| each stock's equity days are the days its STOCKS headers list it | yes |
| each stock's futures are listed on the days it is | yes |
| each index's INDICES_FnO futures and spot days are the days INDICES_FnO lists it | yes |
| every stock is NSE's | yes |
| stock ids are the distinct tradingsymbols | yes |
| stock future ids are the distinct (symbol, expiry) pairs | yes |
| index future ids are the distinct (index, expiry) pairs | yes |
| the rebuild reproduced the whole log | yes |
| every registered index day has its market row | yes |
| nothing was refused | yes |

### `tvheaders.py`

```python
"""The header of every matrix file of an archive, by tickvault's own readers, one JSON line each.

A STOCKS day is about 5.8 GB raw and tickvault's readers decompress a whole
file, so each file's zstd stream is read only as far as its first record, the
header, and that record alone is handed to StockBinReader or IndexFnoBinReader,
whose own header() decodes it. The archive is mounted read-only and only read.
"""
import json
import re
import struct
import sys
from pathlib import Path

import zstandard
from app.bin_codec.reader import IndexFnoBinReader, StockBinReader

DAY_FILE = re.compile(r"^\d{4}-\d{2}-\d{2}(\.p\d+)?\.bin\.zst$")
READERS = {"INDICES_FnO": IndexFnoBinReader, "STOCKS": StockBinReader}


def read_exactly(stream, size: int) -> bytes:
    parts, wanted = [], size
    while wanted > 0:
        chunk = stream.read(wanted)
        if not chunk:
            break
        parts.append(chunk)
        wanted -= len(chunk)
    return b"".join(parts)


def first_record(path: Path) -> bytes:
    with zstandard.ZstdDecompressor().stream_reader(open(path, "rb"), closefd=True) as stream:
        prefix = read_exactly(stream, 4)
        (length,) = struct.unpack("<I", prefix)
        return prefix + read_exactly(stream, length)


def header_of(folder: str, path: Path):
    reader = READERS[folder](path)
    reader._buf = first_record(path)
    reader._size = len(reader._buf)
    reader._scan()
    return reader.header()


def main() -> None:
    root = Path(sys.argv[1])
    for folder in READERS:
        base = root / folder
        if not base.is_dir():
            continue
        for path in sorted(base.iterdir()):
            if not DAY_FILE.match(path.name):
                continue
            name = f"{folder}/{path.name}"
            try:
                header = header_of(folder, path)
            except Exception as error:
                print(json.dumps({"file": name, "error": repr(error)}), flush=True)
                continue
            refs = header.stocks if folder == "STOCKS" else header.indices
            symbols = [ref.tradingsymbol if folder == "STOCKS" else ref.underlying for ref in refs]
            print(
                json.dumps(
                    {
                        "file": name,
                        "trading_date": header.trading_date,
                        "schema_version": header.schema_version,
                        "rows": symbols,
                        "futures": [[str(f.expiry) for f in ref.futures] for ref in refs],
                        "tokens": [[ref.spot_token] + [f.token for f in ref.futures] for ref in refs],
                    }
                ),
                flush=True,
            )


main()
```

### `compare.py`

```python
"""B3's evidence, joined: check register's report against tickvault's headers.

Usage: compare.py <check register report> <tvheaders.jsonl>. Prints one JSON
object of checks and counts; every check must be true.
"""
import json
import sys
from collections import defaultdict

report = json.load(open(sys.argv[1]))
headers = [json.loads(line) for line in open(sys.argv[2])]
errors = [h for h in headers if "error" in h]
by_source = defaultdict(lambda: defaultdict(set))
contracts = defaultdict(set)
for h in headers:
    if "error" in h:
        continue
    source = h["file"].split("/")[0]
    for row, expiries in zip(h["rows"], h["futures"]):
        by_source[source][row].add(h["trading_date"])
        kind = "stock_future" if source == "STOCKS" else "index_future"
        contracts[kind].update((row, expiry) for expiry in expiries)
underlyings = {u["name"]: u for u in report["catalogue"]["underlyings"]}
listed_stocks = {name for name, u in underlyings.items() if u["kind"] == "stock"}
held_stocks = set(by_source["STOCKS"])


def days(name, instrument, source):
    for found in underlyings.get(name, {}).get("instruments", []):
        if found["instrument"] == instrument and found["source"] == source:
            return found["days"]
    return None


stock_days = {s: (days(s, "equity", "STOCKS"), len(d)) for s, d in by_source["STOCKS"].items()}
stock_future_days = {s: days(s, "futures", "STOCKS") for s in by_source["STOCKS"]}
index_days = {
    i: (days(i, "futures", "INDICES_FnO"), days(i, "spot", "INDICES_FnO"), len(d))
    for i, d in by_source["INDICES_FnO"].items()
}
groups = defaultdict(int)
for group in report["ids"]["groups"]:
    groups[group["kind"]] += group["ids"]
market = report["market"]
checks = {
    "tickvault read every matrix header": not errors,
    "the catalogue lists every F&O stock the archive holds, and no other": listed_stocks == held_stocks,
    "each stock's equity days are the days its STOCKS headers list it": all(a == b for a, b in stock_days.values()),
    "each stock's futures are listed on the days it is": all(
        stock_future_days[s] == stock_days[s][1] for s in stock_future_days
    ),
    "each index's INDICES_FnO futures and spot days are the days INDICES_FnO lists it": all(
        f == n and s == n for f, s, n in index_days.values()
    ),
    "every stock is NSE's": all(underlyings[s]["exchange"] == "NSE" for s in listed_stocks),
    "stock ids are the distinct tradingsymbols": groups["stock"] == len(held_stocks),
    "stock future ids are the distinct (symbol, expiry) pairs": groups["stock_future"] == len(contracts["stock_future"]),
    "index future ids are the distinct (index, expiry) pairs": groups["index_future"] == len(contracts["index_future"]),
    "the rebuild reproduced the whole log": report["rebuild"]["reproduced"],
    "every registered index day has its market row": market["days_without_a_row"] == 0
    and all(f["rows"] == f["registered_days"] for f in market["files"]),
    "nothing was refused": report["refused"] == [] and market["written"]["refused"] == [],
}
counts = {
    "matrix files read by tickvault": len(headers),
    "stocks": len(held_stocks),
    "stock futures": len(contracts["stock_future"]),
    "indices in INDICES_FnO": sorted(by_source["INDICES_FnO"]),
    "index futures": len(contracts["index_future"]),
    "ids by kind": dict(sorted(groups.items())),
    "ids": report["ids"]["total"],
    "registered": report["registered"],
    "unclassified": report["unclassified"],
    "rebuild": {k: report["rebuild"][k] for k in ("source_days", "keys")},
    "log": {k: report["log"][k] for k in ("bytes", "records", "truncated_bytes")},
    "market rows written": market["written"]["rows"],
    "market rows by file": {f["underlying"]: f["rows"] for f in market["files"]},
    "registered index days": sum(f["registered_days"] for f in market["files"]),
    "catalogue underlyings": len(underlyings),
    "peak_rss_kib": report["peak_rss_kib"],
    "timing_ms": report["timing"],
}
print(json.dumps({"checks": checks, "all": all(checks.values()), "counts": counts}, indent=1))
```

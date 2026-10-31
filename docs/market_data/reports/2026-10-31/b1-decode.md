# B1's decode check on beonedge, 2026-10-31

**Written by the B1 build on 2026-10-31 at 06:4x IST, from runs between 05:52 and 06:39 IST on a Saturday, with tickvault idle.** Every file of the archive, the index chains and both matrix folders, was decoded by `ssp-app check decode` at commit `dd43951` and compared, file by file, with tickvault's own `scan_frames` at `5f62a2f`. Both ran in throwaway containers on `beonedge`, as uid 10001, with the archive mounted read-only and no network; nothing was written to the archive. Never rewritten; a later check gets its own folder.

## When, and whether tickvault was idle

Saturday 2026-10-31 is no trading day (PRJ-6). Each check, read-only over `ssh -o BatchMode=yes beonedge`, counted the raw `*.bin` files written in the previous 5 minutes under tickvault's live `MARKET_DATA/INDICES`, `INDICES_FnO` and `STOCKS` (`find -mmin -5`) and read the last day file in the archive's `INDICES/NIFTY/`:

| Check | IST | Raw files written in the last 5 min | Last NIFTY day archived |
| --- | --- | --- | --- |
| while the images were built | 05:52:09 | 0 | 2026-10-30 |
| before shipping the images | 05:54:51 | 0 | 2026-10-30 |
| before the first decode run | 05:59:36 | 0 | 2026-10-30 |
| before the decode run | 06:15:06 | 0 | 2026-10-30 |
| before the first scan run | 06:18:38 | 0 | 2026-10-30 |
| after the first runs | 06:22:34 | 0 | 2026-10-30 |
| before shipping the scan image again | 06:27:47 | 0 | 2026-10-30 |
| before the scan run | 06:31:39 | 0 | 2026-10-30 |
| after the scan run | 06:38:56 | 0 | 2026-10-30 |

## The machine and the containers

- **`beonedge`:** x86_64, 8 cores, 14 GiB of memory (11 GiB available), Docker (`uname -m`, `nproc`, `free -g`).
- **The check** ran with ssp-app's planned share (architecture §6): `--cpus 1.5 --memory 1280m`.
- **The scan** ran with `--cpus 1 --memory 1g` and no tmpfs of its own, since it decompresses as a stream (below).
- **Both** ran `--rm --pull never --user 10001:10001 --network none --read-only --tmpfs /tmp --cap-drop ALL --security-opt no-new-privileges:true`, with `/srv/data/DATA_DOWNLOADER/ARCHIVE` mounted `:ro`, as one sequence held under `.temp/tracks/beonedge.lock` with the loading and the removal, one `ssp-*` container at a time.

## The images

Built on `falcon` (22 cores, 15 GiB) at `dd43951`, and loaded with `docker save … | ssh -o BatchMode=yes beonedge docker load` (both in 283.8 s; the scan image again, alone, in 231.3 s).

| Image | From | Build wall time | Size (`falcon`) | Size (`beonedge`) |
| --- | --- | --- | --- | --- |
| `ssp-app:b1-dd43951` | `docker/app.Dockerfile` at `dd43951` | 119.9 s | 116 MB | 247 MB |
| `ssp-tvscan:5f62a2f` | the Dockerfile below: `python:3.13-slim-trixie`, numpy 2.5.1, zstandard 0.25.0, and tickvault's `backend/app/__init__.py` and `backend/app/bin_codec/` exported by `git archive 5f62a2f` | 10.1 s (2.0 s again, cached) | 220 MB | 465 MB |

**Rehearsed on `falcon` first,** over one root holding `tests/fixtures/archive/INDICES` and `tests/fixtures/matrix/`'s `STOCKS` and `INDICES_FnO`: the image's report equalled `cargo run -- check decode`'s once `archive`, `decode_ms` and `raw_mb_per_s` were deleted with jq, and the scan agreed with it on all 9 files. Over the fixtures, the scan's stand-in gave the manifest's `scan_frames` for all 14 complete files it was run on.

## The commands

```bash
docker run --rm --pull never --name ssp-check-b1 --user 10001:10001 --network none --read-only --tmpfs /tmp \
  --cap-drop ALL --security-opt no-new-privileges:true --cpus 1.5 --memory 1280m \
  -v /srv/data/DATA_DOWNLOADER/ARCHIVE:/data/archive:ro ssp-app:b1-dd43951 check decode --archive /data/archive
docker run --rm --pull never --name ssp-tvscan-b1 --user 10001:10001 --network none --read-only --tmpfs /tmp \
  --cap-drop ALL --security-opt no-new-privileges:true --cpus 1 --memory 1g \
  -v /srv/data/DATA_DOWNLOADER/ARCHIVE:/data/archive:ro ssp-tvscan:5f62a2f /data/archive
docker image rm ssp-app:b1-dd43951 ssp-tvscan:5f62a2f
```

Each was run as `ssh -n -o BatchMode=yes beonedge "<command>"` from `falcon`, its stdout saved there, and timed with `date +%s.%N` around the ssh. Afterwards `docker ps -a --filter name=ssp-check-b1 --filter name=ssp-tvscan-b1` and `docker image ls --filter 'reference=ssp-*'` on `beonedge` listed nothing, `ssp-placeholder` was not touched (up 39 hours), and no `ssp-*` image was left on `falcon`.

**Two first runs did not count:**

- The first decode, at 05:59, ran without `-n`: its ssh, in the background, read its terminal and was stopped (SIGTTIN), so the report waited in the connection. It was killed and the decode run again at 06:15, with the images still loaded and the lock taken again at once.
- The first scan, at 06:18, was killed at its 1 GiB cap (exit 137) after 235.8 s, on STOCKS 2026-07-24, a day that compresses to 70.6 MB against 150 to 200 MB for its neighbours. Its size pass fed 1 MiB of compressed input at a time to zstandard's `decompressobj`, which returns all of that input's output at once. The script below reads the decompressed stream in 1 MiB pieces instead; over a 2 GB raw file made from the fixtures, its peak memory fell from 1,938 MiB to 48 MiB. The scan then ran whole from 06:31.

The scan image's Dockerfile:

```dockerfile
FROM python:3.13-slim-trixie
RUN pip install --no-cache-dir numpy==2.5.1 zstandard==0.25.0
COPY tickvault/ /opt/tickvault/
COPY tvscan.py /opt/tvscan.py
ENV PYTHONPATH=/opt/tickvault PYTHONDONTWRITEBYTECODE=1
USER 10001:10001
ENTRYPOINT ["python", "/opt/tvscan.py"]
```

Its script, `tvscan.py`:

```python
"""tickvault's scan_frames over every file of an archive, one JSON line each.

scan_frames walks a raw file with read and a forward seek. A STOCKS day is
about 5.8 GB raw, too large for a tmpfs, so each .bin.zst is decompressed twice
as a stream: once to learn its raw size, then behind a stand-in that answers
exists, stat, read and a forward seek as a regular file of that size would,
so scan_frames runs unchanged. The archive is mounted read-only and only read.
"""

import json
import os
import re
import sys
from pathlib import Path

import zstandard
from app.bin_codec import scan

DAY_FILE = re.compile(r"^\d{4}-\d{2}-\d{2}(\.p\d+)?\.bin\.zst$")
CHUNK = 1 << 20


def decompressor(path: Path):
    return zstandard.ZstdDecompressor().stream_reader(open(path, "rb"), closefd=True)


def raw_size(path: Path) -> int:
    """The raw size, read in bounded chunks.

    A stream cut short yields what it holds, as tickvault's own stream readers do;
    check decode refuses such a file as a read error, so the join shows it.
    """
    total = 0
    with decompressor(path) as stream:
        while chunk := stream.read(CHUNK):
            total += len(chunk)
    return total


class Stream:
    """The decompressed file, read as scan_frames reads a raw one."""

    def __init__(self, path: Path):
        self.stream = decompressor(path)
        self.position = 0

    def read(self, size: int) -> bytes:
        parts = []
        wanted = size
        while wanted > 0:
            chunk = self.stream.read(min(wanted, CHUNK))
            if not chunk:
                break
            parts.append(chunk)
            wanted -= len(chunk)
        data = b"".join(parts)
        self.position += len(data)
        return data

    def seek(self, offset: int, whence: int) -> int:
        if whence != os.SEEK_CUR or offset < 0:
            raise ValueError("only a forward seek from the current place is supported")
        target = self.position + offset
        self.read(offset)
        self.position = target
        return target

    def __enter__(self):
        return self

    def __exit__(self, *exc) -> None:
        self.stream.close()


class Standin:
    def __init__(self, size: int):
        self.size = size

    def exists(self) -> bool:
        return True

    def stat(self):
        return os.stat_result((0o100600, 0, 0, 1, 0, 0, self.size, 0, 0, 0))


def scanned(path: Path) -> dict:
    size = raw_size(path)
    scan.Path = lambda _: Standin(size)
    scan.open = lambda _, mode: Stream(path)
    found = scan.scan_frames(path)
    return {
        "frames": found.frames,
        "first_timestamp_ms": found.first_timestamp_ms,
        "last_timestamp_ms": found.last_timestamp_ms,
        "truncated": found.truncated,
        "raw_bytes": size,
    }


def day_files(root: Path):
    for folder in ("INDICES", "INDICES_FnO", "STOCKS"):
        top = root / folder
        if not top.is_dir():
            continue
        places = [top] if folder != "INDICES" else sorted(p for p in top.iterdir() if p.is_dir() and not p.name.startswith("."))
        for place in places:
            for path in sorted(place.iterdir()):
                if DAY_FILE.match(path.name):
                    yield path


def main(root: Path) -> None:
    for path in day_files(root):
        line = {"file": str(path.relative_to(root))}
        try:
            line.update(scanned(path))
        except (OSError, zstandard.ZstdError) as error:
            line["error"] = str(error)
        print(json.dumps(line), flush=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
```

The join was `compare.py` over `tvscan.jsonl` and `decode.json`, both kept in the build's run folder.

## What was found

**Every file decodes, and nothing is refused whole.** `check decode` exited 0 after 211.1 s. Its summary line: `check decode: 518 files (0 refused), 516 days (0 refused), 11319965 frames kept, 414117 refused, 0 duplicates, 0 torn tails, 611412.3 MB raw in 209411 ms, 2919.7 MB/s`.

| Folder | Days | Files | First | Last | Compressed MB | Raw GB | Frames kept | Frames refused | Sequence resets |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `INDICES/` | 390 | 392 | 2026-07-23 | 2026-10-30 | 6,089 | 218.2 | 8,453,549 | 414,117 | 291 |
| `INDICES_FnO/` | 57 | 57 | 2026-08-10 | 2026-10-30 | 397 | 10.8 | 1,298,792 | 0 | 53 |
| `STOCKS/` | 69 | 69 | 2026-07-23 | 2026-10-30 | 12,740 | 382.4 | 1,567,624 | 0 | 62 |
| **all** | **516** | **518** | | | **19,227** | **611.4** | **11,319,965** | **414,117** | **406** |

- **Records:** 11,734,600, of which 11,734,082 are data frames (the other 518 are the headers). Every data frame is either kept or refused.
- **Duplicates: 0. Torn tails: 0.** Files refused: 0. Days refused: 0. No matrix frame is refused.
- **The chains** are A1's 384 days and the six of 2026-10-30. Their refusals are A1's exactly: 414,117 frames, every one `header_axis_mismatch`, on the same 26 schema-1 days; 144 days are `axis_untrusted`.
- **The only entry set apart** is `STOCKS/.2026-07-24.bin.zst.no_ohoyh.tmp`, a dotfile, as the 2026-10-28 survey found it.

| Underlying | Days | Files | First | Last | Compressed MB | Raw GB | Frames kept | Frames refused | Schema-1 days |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| BANKEX | 57 | 57 | 2026-08-10 | 2026-10-30 | 130 | 32.6 | 1,298,723 | 0 | 16 |
| BANKNIFTY | 69 | 69 | 2026-07-23 | 2026-10-30 | 1,387 | 39.2 | 1,567,555 | 0 | 28 |
| FINNIFTY | 69 | 70 | 2026-07-23 | 2026-10-30 | 311 | 37.7 | 1,512,829 | 54,726 | 28 |
| MIDCPNIFTY | 57 | 57 | 2026-08-10 | 2026-10-30 | 470 | 32.6 | 1,178,559 | 120,164 | 16 |
| NIFTY | 69 | 70 | 2026-07-23 | 2026-10-30 | 1,537 | 37.0 | 1,371,600 | 195,955 | 28 |
| SENSEX | 69 | 69 | 2026-07-23 | 2026-10-30 | 2,255 | 39.1 | 1,524,283 | 43,272 | 28 |

## The comparison with tickvault's `scan_frames`

**518 of 518 files match:** 392 index chain files, 57 INDICES_FnO files and 69 STOCKS files agree on the frame count (`frames` against `data_frames`), the first and last timestamps, truncation (`truncated` against a torn tail) and the raw size. No file was found by one side only, and `scan_frames` read every file without an error.

## The decode rate

The check decoded 611.4 GB raw from 19.2 GB compressed in 209.4 s of decode time (211.1 s wall, ssh included) on 1.5 cores: **2,920 MB/s overall**. By folder: the chains 3,344 MB/s (218.2 GB in 65.3 s; days from 1,598 to 9,284, median 3,205), STOCKS 2,750 (382.4 GB in 139.1 s; days from 2,379 to 4,650, median 2,715), INDICES_FnO 2,123 (10.8 GB in 5.1 s; days from 1,315 to 3,003, median 2,181). The scan took 436.1 s wall, since it decompresses each file twice.

## The matrices

- **STOCKS** holds 208 to 218 stocks a day (210 on 28 days, 208 on 20, 213 on 18, 218 on 3) and 622 to 648 futures; **INDICES_FnO** the same 6 indices every day, with 18 futures. Every header is schema 1.
- **No matrix day has a `.pN` segment:** the archive's only segments are A1's two `INDICES/…/2026-08-31.p2.bin.zst`, so the matrices' header-axis segments are exercised by the fixtures only.
- **Restarts behind a header:** 62 sequence resets in 22 of the 69 STOCKS files and 53 in 16 of the 57 INDICES_FnO files, where tickvault restarted and appended behind the day's header. `resolve_segment_path` compares a header's row count only, so a restart that kept the count but listed other instruments would not show in the file. tickvault rebuilds a restarted board from that day's archived instrument snapshot (`kite/instruments.py`, `InstrumentStore.get` without `refresh`, called by `capture/bootstrap.py`, at `5f62a2f`), so a restart on the same day lists the same rows in the same order.

## Every matrix day

"Rows" and "Futures" are the header's; "First" and "Last" the first and last kept frames in IST; "Resets" the file's sequence resets; "scan_frames" the comparison above.
### STOCKS

| Date | Rows | Futures | Frames kept | First | Last | Resets | Raw MB | Compressed MB | MB/s | scan_frames |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-07-23 | 210 | 625 | 22,594 | 09:12:50 | 15:30:01 | 0 | 5,496.9 | 176.4 | 2,724 | agrees |
| 2026-07-24 | 210 | 625 | 23,362 | 09:00:08 | 15:29:59 | 0 | 5,683.7 | 70.6 | 3,997 | agrees |
| 2026-07-27 | 210 | 625 | 19,846 | 09:59:15 | 15:30:00 | 0 | 4,828.3 | 152.2 | 2,693 | agrees |
| 2026-07-28 | 210 | 625 | 23,582 | 09:00:06 | 15:35:03 | 3 | 5,737.2 | 184.8 | 2,779 | agrees |
| 2026-07-29 | 208 | 622 | 23,516 | 09:00:06 | 15:32:01 | 0 | 5,667.0 | 186.9 | 2,689 | agrees |
| 2026-07-30 | 208 | 622 | 23,516 | 09:00:08 | 15:32:03 | 0 | 5,667.0 | 190.3 | 2,823 | agrees |
| 2026-07-31 | 208 | 622 | 23,513 | 09:00:07 | 15:32:03 | 1 | 5,666.3 | 77.5 | 4,650 | agrees |
| 2026-08-03 | 208 | 622 | 24,101 | 09:00:09 | 15:42:03 | 2 | 5,808.0 | 182.5 | 2,746 | agrees |
| 2026-08-04 | 208 | 622 | 23,478 | 09:00:07 | 15:42:01 | 1 | 5,657.9 | 184.5 | 2,747 | agrees |
| 2026-08-05 | 208 | 622 | 19,804 | 09:00:07 | 15:42:04 | 1 | 4,772.5 | 152.1 | 2,800 | agrees |
| 2026-08-06 | 208 | 622 | 18,014 | 09:10:07 | 15:42:01 | 1 | 4,341.1 | 138.3 | 2,906 | agrees |
| 2026-08-07 | 208 | 622 | 23,506 | 09:10:07 | 15:42:01 | 0 | 5,664.6 | 182.5 | 2,853 | agrees |
| 2026-08-10 | 208 | 622 | 19,295 | 10:08:25 | 15:29:59 | 0 | 4,649.8 | 154.9 | 2,806 | agrees |
| 2026-08-11 | 208 | 622 | 20,814 | 09:20:06 | 15:29:59 | 5 | 5,015.9 | 166.5 | 2,546 | agrees |
| 2026-08-12 | 208 | 622 | 22,425 | 09:15:08 | 15:29:59 | 1 | 5,404.1 | 183.1 | 2,683 | agrees |
| 2026-08-13 | 208 | 622 | 21,818 | 09:15:06 | 15:29:59 | 6 | 5,257.8 | 171.0 | 2,712 | agrees |
| 2026-08-14 | 208 | 622 | 22,055 | 09:15:05 | 15:29:59 | 3 | 5,314.9 | 173.8 | 2,764 | agrees |
| 2026-08-17 | 208 | 622 | 22,292 | 09:15:06 | 15:29:59 | 3 | 5,372.0 | 177.1 | 2,546 | agrees |
| 2026-08-18 | 208 | 622 | 22,847 | 09:15:08 | 15:39:59 | 5 | 5,505.8 | 174.6 | 2,865 | agrees |
| 2026-08-19 | 208 | 622 | 22,704 | 09:15:07 | 15:39:59 | 2 | 5,471.3 | 158.9 | 3,091 | agrees |
| 2026-08-20 | 208 | 622 | 22,680 | 09:15:06 | 15:39:59 | 3 | 5,465.5 | 161.9 | 2,990 | agrees |
| 2026-08-21 | 208 | 622 | 22,951 | 09:15:07 | 15:39:59 | 3 | 5,530.9 | 167.5 | 2,970 | agrees |
| 2026-08-24 | 208 | 622 | 22,750 | 09:15:07 | 15:39:59 | 2 | 5,482.4 | 159.3 | 3,046 | agrees |
| 2026-08-25 | 208 | 622 | 22,560 | 09:15:08 | 15:39:59 | 6 | 5,436.6 | 165.9 | 2,989 | agrees |
| 2026-08-26 | 210 | 629 | 22,799 | 09:15:05 | 15:39:59 | 1 | 5,546.8 | 176.9 | 2,762 | agrees |
| 2026-08-27 | 210 | 629 | 22,655 | 09:15:07 | 15:39:59 | 4 | 5,511.7 | 184.4 | 2,775 | agrees |
| 2026-08-28 | 210 | 629 | 19,708 | 10:08:59 | 15:39:59 | 3 | 4,794.7 | 148.0 | 2,956 | agrees |
| 2026-08-31 | 210 | 629 | 22,608 | 09:15:04 | 15:39:59 | 4 | 5,500.3 | 184.2 | 2,785 | agrees |
| 2026-09-01 | 210 | 629 | 23,067 | 09:15:00 | 15:39:59 | 0 | 5,612.0 | 190.9 | 2,819 | agrees |
| 2026-09-02 | 210 | 629 | 23,089 | 09:15:00 | 15:39:59 | 0 | 5,617.3 | 200.1 | 2,679 | agrees |
| 2026-09-03 | 210 | 629 | 23,042 | 09:15:00 | 15:39:59 | 0 | 5,605.9 | 193.1 | 2,587 | agrees |
| 2026-09-04 | 210 | 629 | 23,065 | 09:15:00 | 15:39:59 | 0 | 5,611.5 | 183.7 | 2,733 | agrees |
| 2026-09-07 | 210 | 629 | 23,066 | 09:15:00 | 15:39:59 | 0 | 5,611.7 | 179.7 | 2,637 | agrees |
| 2026-09-08 | 210 | 629 | 23,094 | 09:15:00 | 15:39:59 | 0 | 5,618.5 | 181.3 | 2,661 | agrees |
| 2026-09-09 | 210 | 629 | 23,089 | 09:15:00 | 15:39:59 | 0 | 5,617.3 | 193.1 | 2,772 | agrees |
| 2026-09-10 | 210 | 629 | 23,089 | 09:15:00 | 15:39:59 | 0 | 5,617.3 | 184.5 | 2,756 | agrees |
| 2026-09-11 | 210 | 629 | 23,088 | 09:15:00 | 15:39:59 | 0 | 5,617.1 | 195.2 | 2,750 | agrees |
| 2026-09-15 | 210 | 629 | 23,100 | 09:15:00 | 15:39:59 | 0 | 5,620.0 | 199.0 | 2,711 | agrees |
| 2026-09-16 | 210 | 629 | 23,089 | 09:15:00 | 15:39:59 | 0 | 5,617.3 | 201.4 | 2,696 | agrees |
| 2026-09-17 | 210 | 629 | 23,074 | 09:15:00 | 15:39:59 | 0 | 5,613.7 | 194.9 | 2,718 | agrees |
| 2026-09-18 | 210 | 629 | 23,089 | 09:15:00 | 15:39:59 | 0 | 5,617.3 | 190.2 | 2,664 | agrees |
| 2026-09-21 | 210 | 629 | 23,089 | 09:15:00 | 15:39:59 | 0 | 5,617.3 | 178.8 | 2,846 | agrees |
| 2026-09-22 | 210 | 629 | 23,100 | 09:15:00 | 15:39:59 | 0 | 5,620.0 | 187.5 | 2,785 | agrees |
| 2026-09-23 | 210 | 629 | 22,838 | 09:15:00 | 15:39:59 | 2 | 5,556.2 | 166.8 | 3,067 | agrees |
| 2026-09-24 | 210 | 629 | 23,100 | 09:15:00 | 15:39:59 | 0 | 5,620.0 | 185.7 | 2,782 | agrees |
| 2026-09-25 | 210 | 629 | 23,088 | 09:15:00 | 15:39:59 | 0 | 5,617.1 | 187.7 | 2,695 | agrees |
| 2026-09-28 | 210 | 629 | 23,100 | 09:15:00 | 15:39:59 | 0 | 5,620.0 | 185.5 | 2,590 | agrees |
| 2026-09-29 | 210 | 629 | 23,100 | 09:15:00 | 15:39:59 | 0 | 5,620.0 | 192.7 | 2,601 | agrees |
| 2026-09-30 | 213 | 635 | 23,088 | 09:15:00 | 15:39:59 | 0 | 5,696.9 | 197.5 | 2,709 | agrees |
| 2026-10-01 | 213 | 635 | 23,089 | 09:15:00 | 15:39:59 | 0 | 5,697.1 | 218.4 | 2,616 | agrees |
| 2026-10-05 | 213 | 635 | 23,099 | 09:15:00 | 15:39:59 | 0 | 5,699.6 | 205.2 | 2,618 | agrees |
| 2026-10-06 | 213 | 635 | 23,074 | 09:15:00 | 15:39:59 | 0 | 5,693.4 | 196.7 | 2,715 | agrees |
| 2026-10-07 | 213 | 635 | 23,089 | 09:15:00 | 15:39:59 | 0 | 5,697.1 | 207.9 | 2,607 | agrees |
| 2026-10-08 | 213 | 635 | 23,088 | 09:15:00 | 15:39:59 | 0 | 5,696.9 | 213.9 | 2,581 | agrees |
| 2026-10-09 | 213 | 635 | 23,077 | 09:15:00 | 15:39:59 | 0 | 5,694.1 | 208.3 | 2,621 | agrees |
| 2026-10-12 | 213 | 635 | 23,088 | 09:15:00 | 15:39:59 | 0 | 5,696.9 | 205.4 | 2,554 | agrees |
| 2026-10-13 | 213 | 635 | 23,089 | 09:15:00 | 15:39:59 | 0 | 5,697.1 | 206.3 | 2,680 | agrees |
| 2026-10-14 | 213 | 635 | 23,100 | 09:15:00 | 15:39:59 | 0 | 5,699.8 | 211.3 | 2,671 | agrees |
| 2026-10-15 | 213 | 635 | 23,100 | 09:15:00 | 15:39:59 | 0 | 5,699.8 | 211.7 | 2,636 | agrees |
| 2026-10-16 | 213 | 635 | 23,083 | 09:15:00 | 15:39:59 | 0 | 5,695.6 | 215.8 | 2,478 | agrees |
| 2026-10-19 | 213 | 635 | 22,603 | 09:23:17 | 15:39:59 | 0 | 5,577.2 | 206.5 | 2,416 | agrees |
| 2026-10-21 | 213 | 635 | 23,089 | 09:15:00 | 15:39:59 | 0 | 5,697.1 | 209.3 | 2,379 | agrees |
| 2026-10-22 | 213 | 635 | 23,073 | 09:15:00 | 15:39:59 | 0 | 5,693.2 | 212.8 | 2,629 | agrees |
| 2026-10-23 | 213 | 635 | 23,078 | 09:15:00 | 15:39:59 | 0 | 5,694.4 | 212.4 | 2,697 | agrees |
| 2026-10-26 | 213 | 635 | 23,100 | 09:15:00 | 15:39:59 | 0 | 5,699.8 | 203.5 | 2,645 | agrees |
| 2026-10-27 | 213 | 635 | 23,100 | 09:15:00 | 15:39:59 | 0 | 5,699.8 | 194.8 | 2,923 | agrees |
| 2026-10-28 | 218 | 648 | 23,100 | 09:15:00 | 15:39:59 | 0 | 5,832.9 | 213.3 | 2,725 | agrees |
| 2026-10-29 | 218 | 648 | 23,089 | 09:15:00 | 15:39:59 | 0 | 5,830.1 | 213.5 | 2,658 | agrees |
| 2026-10-30 | 218 | 648 | 23,079 | 09:15:00 | 15:39:59 | 0 | 5,827.6 | 217.4 | 2,678 | agrees |

### INDICES_FnO

| Date | Rows | Futures | Frames kept | First | Last | Resets | Raw MB | Compressed MB | MB/s | scan_frames |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-08-10 | 6 | 18 | 19,295 | 10:08:25 | 15:29:59 | 0 | 159.8 | 4.9 | 1,682 | agrees |
| 2026-08-11 | 6 | 18 | 20,814 | 09:20:06 | 15:29:59 | 5 | 172.3 | 5.0 | 2,241 | agrees |
| 2026-08-12 | 6 | 18 | 22,425 | 09:15:08 | 15:29:59 | 1 | 185.7 | 6.0 | 2,233 | agrees |
| 2026-08-13 | 6 | 18 | 21,818 | 09:15:06 | 15:29:59 | 6 | 180.7 | 5.2 | 1,945 | agrees |
| 2026-08-14 | 6 | 18 | 22,055 | 09:15:05 | 15:29:59 | 3 | 182.6 | 5.5 | 2,617 | agrees |
| 2026-08-17 | 6 | 18 | 22,292 | 09:15:06 | 15:29:59 | 3 | 184.6 | 5.7 | 2,342 | agrees |
| 2026-08-18 | 6 | 18 | 22,847 | 09:15:08 | 15:39:59 | 5 | 189.2 | 5.8 | 2,340 | agrees |
| 2026-08-19 | 6 | 18 | 22,704 | 09:15:07 | 15:39:59 | 2 | 188.0 | 7.1 | 2,230 | agrees |
| 2026-08-20 | 6 | 18 | 22,680 | 09:15:06 | 15:39:59 | 3 | 187.8 | 6.3 | 1,746 | agrees |
| 2026-08-21 | 6 | 18 | 22,951 | 09:15:07 | 15:39:59 | 3 | 190.0 | 6.3 | 2,134 | agrees |
| 2026-08-24 | 6 | 18 | 22,750 | 09:15:07 | 15:39:59 | 2 | 188.4 | 7.2 | 1,667 | agrees |
| 2026-08-25 | 6 | 18 | 22,560 | 09:15:08 | 15:39:59 | 6 | 186.8 | 7.8 | 1,758 | agrees |
| 2026-08-26 | 6 | 18 | 22,799 | 09:15:05 | 15:39:59 | 1 | 188.8 | 6.1 | 1,722 | agrees |
| 2026-08-27 | 6 | 18 | 22,655 | 09:15:07 | 15:39:59 | 4 | 187.6 | 6.6 | 2,321 | agrees |
| 2026-08-28 | 6 | 18 | 19,708 | 10:08:59 | 15:39:59 | 3 | 163.2 | 4.4 | 2,326 | agrees |
| 2026-08-31 | 6 | 18 | 22,608 | 09:15:04 | 15:39:59 | 4 | 187.2 | 5.4 | 2,436 | agrees |
| 2026-09-01 | 6 | 18 | 23,067 | 09:15:00 | 15:39:59 | 0 | 191.0 | 5.5 | 2,474 | agrees |
| 2026-09-02 | 6 | 18 | 23,089 | 09:15:00 | 15:39:59 | 0 | 191.2 | 6.1 | 2,600 | agrees |
| 2026-09-03 | 6 | 18 | 23,042 | 09:15:00 | 15:39:59 | 0 | 190.8 | 5.7 | 2,270 | agrees |
| 2026-09-04 | 6 | 18 | 23,065 | 09:15:00 | 15:39:59 | 0 | 191.0 | 5.2 | 2,854 | agrees |
| 2026-09-07 | 6 | 18 | 23,066 | 09:15:00 | 15:39:59 | 0 | 191.0 | 5.1 | 3,003 | agrees |
| 2026-09-08 | 6 | 18 | 23,094 | 09:15:00 | 15:39:59 | 0 | 191.2 | 5.6 | 2,795 | agrees |
| 2026-09-09 | 6 | 18 | 23,089 | 09:15:00 | 15:39:59 | 0 | 191.2 | 6.3 | 2,110 | agrees |
| 2026-09-10 | 6 | 18 | 23,089 | 09:15:00 | 15:39:59 | 0 | 191.2 | 6.1 | 2,451 | agrees |
| 2026-09-11 | 6 | 18 | 23,088 | 09:15:00 | 15:39:59 | 0 | 191.2 | 7.1 | 2,282 | agrees |
| 2026-09-15 | 6 | 18 | 23,100 | 09:15:00 | 15:39:59 | 0 | 191.3 | 6.8 | 2,274 | agrees |
| 2026-09-16 | 6 | 18 | 23,089 | 09:15:00 | 15:39:59 | 0 | 191.2 | 7.0 | 2,422 | agrees |
| 2026-09-17 | 6 | 18 | 23,074 | 09:15:00 | 15:39:59 | 0 | 191.1 | 7.3 | 2,273 | agrees |
| 2026-09-18 | 6 | 18 | 23,089 | 09:15:00 | 15:39:59 | 0 | 191.2 | 6.6 | 2,332 | agrees |
| 2026-09-21 | 6 | 18 | 23,089 | 09:15:00 | 15:39:59 | 0 | 191.2 | 6.0 | 2,402 | agrees |
| 2026-09-22 | 6 | 18 | 23,100 | 09:15:00 | 15:39:59 | 0 | 191.3 | 6.9 | 1,893 | agrees |
| 2026-09-23 | 6 | 18 | 22,838 | 09:15:00 | 15:39:59 | 2 | 189.1 | 7.3 | 1,926 | agrees |
| 2026-09-24 | 6 | 18 | 23,100 | 09:15:00 | 15:39:59 | 0 | 191.3 | 8.6 | 2,179 | agrees |
| 2026-09-25 | 6 | 18 | 23,088 | 09:15:00 | 15:39:59 | 0 | 191.2 | 7.5 | 2,112 | agrees |
| 2026-09-28 | 6 | 18 | 23,100 | 09:15:00 | 15:39:59 | 0 | 191.3 | 7.9 | 1,890 | agrees |
| 2026-09-29 | 6 | 18 | 23,100 | 09:15:00 | 15:39:59 | 0 | 191.3 | 8.5 | 2,042 | agrees |
| 2026-09-30 | 6 | 18 | 23,088 | 09:15:00 | 15:39:59 | 0 | 191.2 | 6.7 | 2,387 | agrees |
| 2026-10-01 | 6 | 18 | 23,089 | 09:15:00 | 15:39:59 | 0 | 191.2 | 7.7 | 2,026 | agrees |
| 2026-10-05 | 6 | 18 | 23,099 | 09:15:00 | 15:39:59 | 0 | 191.3 | 7.3 | 2,220 | agrees |
| 2026-10-06 | 6 | 18 | 23,074 | 09:15:00 | 15:39:59 | 0 | 191.1 | 6.4 | 2,506 | agrees |
| 2026-10-07 | 6 | 18 | 23,089 | 09:15:00 | 15:39:59 | 0 | 191.2 | 7.6 | 2,434 | agrees |
| 2026-10-08 | 6 | 18 | 23,088 | 09:15:00 | 15:39:59 | 0 | 191.2 | 7.9 | 1,989 | agrees |
| 2026-10-09 | 6 | 18 | 23,077 | 09:15:00 | 15:39:59 | 0 | 191.1 | 7.4 | 2,364 | agrees |
| 2026-10-12 | 6 | 18 | 23,088 | 09:15:00 | 15:39:59 | 0 | 191.2 | 7.6 | 2,136 | agrees |
| 2026-10-13 | 6 | 18 | 23,089 | 09:15:00 | 15:39:59 | 0 | 191.2 | 7.3 | 2,166 | agrees |
| 2026-10-14 | 6 | 18 | 23,100 | 09:15:00 | 15:39:59 | 0 | 191.3 | 8.1 | 2,031 | agrees |
| 2026-10-15 | 6 | 18 | 23,100 | 09:15:00 | 15:39:59 | 0 | 191.3 | 7.9 | 2,181 | agrees |
| 2026-10-16 | 6 | 18 | 23,083 | 09:15:00 | 15:39:59 | 0 | 191.1 | 8.1 | 1,800 | agrees |
| 2026-10-19 | 6 | 18 | 22,603 | 09:23:17 | 15:39:59 | 0 | 187.2 | 8.1 | 1,942 | agrees |
| 2026-10-21 | 6 | 18 | 23,089 | 09:15:00 | 15:39:59 | 0 | 191.2 | 9.4 | 1,757 | agrees |
| 2026-10-22 | 6 | 18 | 23,073 | 09:15:00 | 15:39:59 | 0 | 191.0 | 9.6 | 1,627 | agrees |
| 2026-10-23 | 6 | 18 | 23,078 | 09:15:00 | 15:39:59 | 0 | 191.1 | 9.9 | 2,070 | agrees |
| 2026-10-26 | 6 | 18 | 23,100 | 09:15:00 | 15:39:59 | 0 | 191.3 | 10.0 | 1,850 | agrees |
| 2026-10-27 | 6 | 18 | 23,100 | 09:15:00 | 15:39:59 | 0 | 191.3 | 9.4 | 1,315 | agrees |
| 2026-10-28 | 6 | 18 | 23,100 | 09:15:00 | 15:39:59 | 0 | 191.3 | 7.8 | 2,045 | agrees |
| 2026-10-29 | 6 | 18 | 23,089 | 09:15:00 | 15:39:59 | 0 | 191.2 | 7.7 | 2,065 | agrees |
| 2026-10-30 | 6 | 18 | 23,079 | 09:15:00 | 15:39:59 | 0 | 191.1 | 6.9 | 2,529 | agrees |

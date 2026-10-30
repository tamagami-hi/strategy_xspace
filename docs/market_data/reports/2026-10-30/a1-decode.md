# A1's decode check on beonedge, 2026-10-30

**Written by the A1 build on 2026-10-30 at 06:15 IST, from runs between 05:55 and 06:08 IST, before the session, with tickvault idle.** Every index chain file of the archive was decoded by `ssp-app check decode` at commit `be9a3a6` and compared, file by file, with tickvault's own `scan_frames` at `5f62a2f`. Both ran in throwaway containers on `beonedge`, as uid 10001, with the archive mounted read-only and no network; nothing was written to the archive. Never rewritten; a later check gets its own folder.

## When, and whether tickvault was idle

Friday 2026-10-30 is a trading day (F&O 09:15–15:40 IST). The plan's idle rule: no raw file written in the last 5 minutes under tickvault's live `MARKET_DATA/INDICES`, `INDICES_FnO` and `STOCKS`, and the time before 08:30 IST. Checked four times, read-only over `ssh -o BatchMode=yes beonedge`:

| Check | IST | Raw files written in the last 5 min | Today's chain files archived |
| --- | --- | --- | --- |
| before the build | 05:55 | 0 | 0 |
| before shipping the images | 05:58 | 0 | 0 |
| before the decode run | 06:03 | 0 | (not checked) |
| before the scan run | 06:05 | 0 | (not checked) |

`INDICES/NIFTY/` ended at `2026-10-29.bin.zst`.

## The machine and the containers

- **`beonedge`:** x86_64, 8 cores, 14 GiB of memory (10 GiB available), Docker. The archive's `INDICES/` held 386 files in 5.6 G (`du -sh`): BANKEX 56, BANKNIFTY 68, FINNIFTY 69, MIDCPNIFTY 56, NIFTY 69, SENSEX 68.
- **The check** ran with ssp-app's planned share (architecture §6): `--cpus 1.5 --memory 1280m`.
- **The scan** ran with `--cpus 1 --memory 2g` and a 1,200 MB tmpfs at `/scratch`, because `scan_frames` walks raw files only and the largest index day is 585 MB raw.
- **Both** ran `--rm --pull never --user 10001:10001 --network none --read-only --tmpfs /tmp --cap-drop ALL --security-opt no-new-privileges:true`, with `/srv/data/DATA_DOWNLOADER/ARCHIVE` mounted `:ro`.

## The images

Built on `falcon` (22 cores, 15 GiB), loaded with `docker save … | ssh -o BatchMode=yes beonedge docker load` (both in 295 s), and removed from both machines afterwards.

| Image | From | Build wall time | Size (`falcon`) | Size (`beonedge`'s `docker image ls`) |
| --- | --- | --- | --- | --- |
| `ssp-app:a1-be9a3a6` | `docker/app.Dockerfile` at `be9a3a6` | 59.2 s (warm cache) | 94.5 MB | 202 MB |
| `ssp-tvscan:5f62a2f` | the Dockerfile below; `python:3.13-slim-trixie`, numpy 2.5.1, zstandard 0.25.0, and tickvault's `backend/app/__init__.py` and `backend/app/bin_codec/` exported by `git archive 5f62a2f` | 9.7 s | 220 MB | 465 MB |

**Rehearsed on `falcon` first,** over `tests/fixtures/archive`: the image's report equalled `cargo run -- check decode` once `archive`, `decode_ms` and `raw_mb_per_s` were deleted with jq, and the scan image's six lines equalled the manifest's `tickvault_scan`. (The rehearsal first failed with `Permission denied` on every file: the generator's copies on `falcon` had mode 0600, because tickvault's `compress_file` writes through a `NamedTemporaryFile`, so uid 10001 in the container could not read them. `chmod -R a+rX` on the local copies fixed it; git records no such mode, and a fresh checkout is 0644. The refusal was the reader working as intended: each file refused as `read`, exit 1.)

## The commands

```bash
docker run --rm --pull never --name ssp-check-a1 --user 10001:10001 --network none --read-only --tmpfs /tmp \
  --cap-drop ALL --security-opt no-new-privileges:true --cpus 1.5 --memory 1280m \
  -v /srv/data/DATA_DOWNLOADER/ARCHIVE:/data/archive:ro ssp-app:a1-be9a3a6 check decode --archive /data/archive

docker run --rm --pull never --name ssp-tvscan-a1 --user 10001:10001 --network none --read-only --tmpfs /tmp \
  --tmpfs /scratch:rw,size=1200m,mode=1777 --cap-drop ALL --security-opt no-new-privileges:true --cpus 1 --memory 2g \
  -v /srv/data/DATA_DOWNLOADER/ARCHIVE:/data/archive:ro ssp-tvscan:5f62a2f /data/archive

docker image rm ssp-app:a1-be9a3a6 ssp-tvscan:5f62a2f
```

Each was run as `ssh -o BatchMode=yes beonedge "<command>"` from `falcon`, its stdout saved there, and timed with `date +%s.%N` around the ssh. Afterwards `docker ps -a --filter name=ssp-check-a1 --filter name=ssp-tvscan-a1` and `docker image ls --filter 'reference=ssp-*'` on `beonedge` listed nothing; `ssp-placeholder` was not touched.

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
"""tickvault's scan_frames over every index chain file of an archive, one JSON line each.

scan_frames walks raw framing only, so each .bin.zst is first decompressed into a
temporary file under /scratch (a tmpfs), which is deleted after its scan. The
archive itself is mounted read-only and only ever read.
"""

import json
import os
import re
import sys
import tempfile
from pathlib import Path

import zstandard
from app.bin_codec import scan

DAY_FILE = re.compile(r"^\d{4}-\d{2}-\d{2}(\.p\d+)?\.bin\.zst$")


def main(root: Path) -> None:
    for folder in sorted((root / "INDICES").iterdir()):
        if folder.name.startswith(".") or not folder.is_dir():
            continue
        for path in sorted(folder.iterdir()):
            if not DAY_FILE.match(path.name):
                continue
            line = {"file": str(path.relative_to(root))}
            try:
                with tempfile.NamedTemporaryFile(dir="/scratch") as raw:
                    with open(path, "rb") as source:
                        zstandard.ZstdDecompressor().copy_stream(source, raw)
                    raw.flush()
                    found = scan.scan_frames(raw.name)
                    line.update(
                        frames=found.frames,
                        first_timestamp_ms=found.first_timestamp_ms,
                        last_timestamp_ms=found.last_timestamp_ms,
                        truncated=found.truncated,
                        raw_bytes=os.path.getsize(raw.name),
                    )
            except (OSError, zstandard.ZstdError) as error:
                line["error"] = str(error)
            print(json.dumps(line), flush=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
```

## What was found

**Every file decodes, and nothing is refused whole.** `check decode` exited 0. Its summary line: `check decode: 386 files (0 refused), 384 days (0 refused), 8315075 frames kept, 414117 refused, 0 duplicates, 0 torn tails, 214761.0 MB raw in 64623 ms, 3323.3 MB/s`.

| Underlying | Days | Files | First | Last | Compressed MB | Raw GB | Frames kept | Frames refused | Schema-1 days |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| BANKEX | 56 | 56 | 2026-08-10 | 2026-10-29 | 129 | 32 | 1275644 | 0 | 16 |
| BANKNIFTY | 68 | 68 | 2026-07-23 | 2026-10-29 | 1364 | 38.6 | 1544476 | 0 | 28 |
| FINNIFTY | 68 | 69 | 2026-07-23 | 2026-10-29 | 308 | 37.1 | 1489750 | 54726 | 28 |
| MIDCPNIFTY | 56 | 56 | 2026-08-10 | 2026-10-29 | 462 | 32 | 1155480 | 120164 | 16 |
| NIFTY | 68 | 69 | 2026-07-23 | 2026-10-29 | 1511 | 36.5 | 1348521 | 195955 | 28 |
| SENSEX | 68 | 68 | 2026-07-23 | 2026-10-29 | 2218 | 38.6 | 1501204 | 43272 | 28 |
| **all** | **384** | **386** | 2026-07-23 | 2026-10-29 | **5,992** | **214.8** | **8,315,075** | **414,117** | **144** |

- **Records:** 8,729,578, of which 8,729,192 are data frames (the other 386 are the headers). Every data frame is either kept or refused, in every file.
- **Duplicates: 0.** No second in the archive has two frames.
- **Torn tails: 0. Frames off their date: 0.** Files refused: 0. Days refused: 0.
- **Refusals: `header_axis_mismatch` only,** 414,117 frames on 26 schema-1 days (below).
- **Sequence resets:** 291, where tickvault restarted.
- **Expiry days:** on 43 days the chain's expiry is the trading date, so DTE 0 is in the archive.

### The schema-1 days, now `axis_untrusted`

**144 days are schema 1, every day from each underlying's first through 2026-08-31, and all 240 days from 2026-09-01 are schema 2:**

| Underlying | Schema-1 days | From | To |
| --- | --- | --- | --- |
| BANKEX | 16 | 2026-08-10 | 2026-08-31 |
| BANKNIFTY | 28 | 2026-07-23 | 2026-08-31 |
| FINNIFTY | 28 | 2026-07-23 | 2026-08-31 |
| MIDCPNIFTY | 16 | 2026-08-10 | 2026-08-31 |
| NIFTY | 28 | 2026-07-23 | 2026-08-31 |
| SENSEX | 28 | 2026-07-23 | 2026-08-31 |

**No day mixes the schemas.** The archive's two segment files, `INDICES/NIFTY/2026-08-31.p2.bin.zst` and `INDICES/FINNIFTY/2026-08-31.p2.bin.zst`, are **schema 1**: header-axis segments that tickvault rolled when the board's width changed, at about 12:00 IST (each base runs 09:15:04–11:59:55 IST, each `.p2` 12:00:47–15:39:59 IST). tickvault's own history says why (`git log`, read-only): the width-change rolling (`resolve_segment_path`) arrived in its commit `28f6c00` (2026-08-30 20:16 IST), and schema 2 (`SCHEMA_VERSION_INDEX = 2`) in `f30d2bd` (2026-08-31 18:47 IST), after that day's close. So 2026-09-01 is the first schema-2 day in all six folders. This corrects the reference, the A1 plan and row 28's text, which took the two `.p2` files for schema 2. The fixtures keep a schema-1 base with a schema-2 `.p2`, the case tickvault's `resolve_index_segment_path` writes when a schema-2 writer meets a schema-1 file, and the reader still handles it.

### The refused frames

Every refusal is a schema-1 frame whose 30 vectors agree with each other but not with its file's header axis:

| Underlying | Days with refusals | Frames refused | Days |
| --- | --- | --- | --- |
| FINNIFTY | 4 | 54,726 | 07-31, 08-03, 08-04, 08-31 |
| MIDCPNIFTY | 7 | 120,164 | 08-11, 08-12, 08-13, 08-14, 08-26, 08-27, 08-28 |
| NIFTY | 13 | 195,955 | 07-28, 07-31, 08-03, 08-04, 08-12, 08-13, 08-14, 08-17, 08-18, 08-26, 08-27, 08-28, 08-31 |
| SENSEX | 2 | 43,272 | 08-04, 08-05 |

- **It reproduces tickvault's own measurement exactly.** Over NIFTY's 14 sessions from 2026-08-11 to 2026-08-28, the reader refuses frames on 8 (08-12, 08-13, 08-14, 08-17, 08-18, 08-26, 08-27, 08-28) and **128,110 frames in all**, the days and the count tickvault's `bin-structure-spec.md` and its remediation plan give for the width damage.
- **Eight days keep only 5 frames:** FINNIFTY 08-04, MIDCPNIFTY 08-14 and 08-26, NIFTY 08-04, 08-26 and 08-27, SENSEX 08-04 and 08-05. Their header came from a five-frame generation, as tickvault found for 2026-08-26 and 08-27.
- **2026-08-31's damage to NIFTY and FINNIFTY is width damage, and is detected.** The reader refuses 9,472 of the 9,477 frames of NIFTY's base file (99.95%) and 4,938 of FINNIFTY's 9,477 (52.1%), the percentages tickvault gives for that day; both `.p2` files decode whole. The reference and row 28 listed these two with the undetectable same-width slides; the slide tickvault measured that day is BANKNIFTY's.
- **BANKNIFTY and BANKEX show no refusal** and are still untrusted: same-width slides cannot be seen in the file (BANKNIFTY kept width 101 all of 2026-08-31 while its window slid, tickvault measured).

## The comparison with tickvault's `scan_frames`

**386 of 386 files match** on the frame count (`frames` against `data_frames`), the first and last timestamps, truncation (`truncated` against a torn tail) and the raw size. No file was found by one side only, and `scan_frames` read every file without an error. The join was `compare.py` over `tvscan.jsonl` and `decode.json`, both kept in the build's run folder.

## The decode rate

The check decoded 214.8 GB raw from 6.0 GB compressed in 64.6 s of decode time (66.0 s wall, ssh included) on 1.5 cores: **3,323 MB/s overall**. Per day (raw MB/s, each day's segments together):

| Underlying | Days | Min | Median | Max |
| --- | --- | --- | --- | --- |
| BANKEX | 56 | 3337 | 7252 | 9324 |
| BANKNIFTY | 68 | 1517 | 2839 | 3903 |
| FINNIFTY | 68 | 3904 | 5558 | 7799 |
| MIDCPNIFTY | 56 | 2863 | 4770 | 6741 |
| NIFTY | 68 | 2126 | 2699 | 4156 |
| SENSEX | 68 | 1471 | 2054 | 3819 |

Over all 384 days: min 1,471, median 3,184, max 9,324 MB/s. NIFTY's days are 442 to 585 MB raw (median 539). **Wall times:** the check 66.0 s, the scan 174.9 s (it decompresses each file to tmpfs before walking it).

## What it means for row 28

- **The reader's conservative reading holds on the real archive:** 144 schema-1 days are `axis_untrusted` and every frame of a width other than its header's is refused, counted and never mapped; nothing was refused whole, so every schema-2 day (240) is readable as it stands.
- **The days row 28 covers are 2026-07-23 (2026-08-10 for MIDCPNIFTY and BANKEX) to 2026-08-31 inclusive, in all six underlyings; no day holds both schemas.**
- **Detectable damage is confined to 26 of the 144 days,** in NIFTY, FINNIFTY, MIDCPNIFTY and SENSEX; on 8 of them only 5 frames survive. Same-width damage is not detectable, so the other 118 schema-1 days stay untrusted too.
- No new question arises: no file or day was refused, no frame was off its date, no schema-1 header axis was refused and no segments disagreed, so no row is added.

## Every day

Raw MB is 10⁶ bytes; ms is decode time; the schema column lists the day's segment schemas.

| Underlying | Date | Files | Schema | Raw MB | ms | MB/s | Kept | Refused | Untrusted |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| BANKEX | 2026-08-10 | 1 | 1 | 473.1 | 87 | 5463 | 19295 | 0 | yes |
| BANKEX | 2026-08-11 | 1 | 1 | 510.4 | 62 | 8297 | 20814 | 0 | yes |
| BANKEX | 2026-08-12 | 1 | 1 | 549.9 | 70 | 7906 | 22425 | 0 | yes |
| BANKEX | 2026-08-13 | 1 | 1 | 535 | 66 | 8046 | 21818 | 0 | yes |
| BANKEX | 2026-08-14 | 1 | 1 | 540.8 | 62 | 8774 | 22055 | 0 | yes |
| BANKEX | 2026-08-17 | 1 | 1 | 546.6 | 72 | 7612 | 22292 | 0 | yes |
| BANKEX | 2026-08-18 | 1 | 1 | 560.2 | 90 | 6223 | 22847 | 0 | yes |
| BANKEX | 2026-08-19 | 1 | 1 | 556.7 | 73 | 7626 | 22704 | 0 | yes |
| BANKEX | 2026-08-20 | 1 | 1 | 556.1 | 75 | 7412 | 22680 | 0 | yes |
| BANKEX | 2026-08-21 | 1 | 1 | 562.8 | 65 | 8682 | 22951 | 0 | yes |
| BANKEX | 2026-08-24 | 1 | 1 | 557.8 | 94 | 5906 | 22750 | 0 | yes |
| BANKEX | 2026-08-25 | 1 | 1 | 553.2 | 99 | 5600 | 22560 | 0 | yes |
| BANKEX | 2026-08-26 | 1 | 1 | 559 | 120 | 4666 | 22799 | 0 | yes |
| BANKEX | 2026-08-27 | 1 | 1 | 555.5 | 147 | 3792 | 22655 | 0 | yes |
| BANKEX | 2026-08-28 | 1 | 1 | 483.2 | 67 | 7166 | 19708 | 0 | yes |
| BANKEX | 2026-08-31 | 1 | 1 | 554.3 | 72 | 7740 | 22608 | 0 | yes |
| BANKEX | 2026-09-01 | 1 | 2 | 584.4 | 80 | 7279 | 23067 | 0 |  |
| BANKEX | 2026-09-02 | 1 | 2 | 585 | 101 | 5788 | 23089 | 0 |  |
| BANKEX | 2026-09-03 | 1 | 2 | 583.8 | 66 | 8846 | 23042 | 0 |  |
| BANKEX | 2026-09-04 | 1 | 2 | 584.4 | 91 | 6389 | 23065 | 0 |  |
| BANKEX | 2026-09-07 | 1 | 2 | 584.4 | 94 | 6198 | 23066 | 0 |  |
| BANKEX | 2026-09-08 | 1 | 2 | 585.1 | 74 | 7905 | 23094 | 0 |  |
| BANKEX | 2026-09-09 | 1 | 2 | 585 | 92 | 6335 | 23089 | 0 |  |
| BANKEX | 2026-09-10 | 1 | 2 | 585 | 95 | 6144 | 23089 | 0 |  |
| BANKEX | 2026-09-11 | 1 | 2 | 573.5 | 78 | 7392 | 23088 | 0 |  |
| BANKEX | 2026-09-15 | 1 | 2 | 585.3 | 78 | 7522 | 23100 | 0 |  |
| BANKEX | 2026-09-16 | 1 | 2 | 585 | 73 | 8033 | 23089 | 0 |  |
| BANKEX | 2026-09-17 | 1 | 2 | 584.6 | 79 | 7373 | 23074 | 0 |  |
| BANKEX | 2026-09-18 | 1 | 2 | 585 | 96 | 6081 | 23089 | 0 |  |
| BANKEX | 2026-09-21 | 1 | 2 | 585 | 76 | 7667 | 23089 | 0 |  |
| BANKEX | 2026-09-22 | 1 | 2 | 585.3 | 87 | 6713 | 23100 | 0 |  |
| BANKEX | 2026-09-23 | 1 | 2 | 576.9 | 118 | 4880 | 22769 | 0 |  |
| BANKEX | 2026-09-24 | 1 | 2 | 579.5 | 174 | 3337 | 23100 | 0 |  |
| BANKEX | 2026-09-25 | 1 | 2 | 585 | 63 | 9324 | 23088 | 0 |  |
| BANKEX | 2026-09-28 | 1 | 2 | 585.3 | 76 | 7726 | 23100 | 0 |  |
| BANKEX | 2026-09-29 | 1 | 2 | 585.3 | 79 | 7407 | 23100 | 0 |  |
| BANKEX | 2026-09-30 | 1 | 2 | 579.2 | 80 | 7206 | 23088 | 0 |  |
| BANKEX | 2026-10-01 | 1 | 2 | 585 | 99 | 5888 | 23089 | 0 |  |
| BANKEX | 2026-10-05 | 1 | 2 | 585.2 | 71 | 8192 | 23099 | 0 |  |
| BANKEX | 2026-10-06 | 1 | 2 | 584.6 | 69 | 8449 | 23074 | 0 |  |
| BANKEX | 2026-10-07 | 1 | 2 | 585 | 76 | 7710 | 23089 | 0 |  |
| BANKEX | 2026-10-08 | 1 | 2 | 585 | 85 | 6845 | 23088 | 0 |  |
| BANKEX | 2026-10-09 | 1 | 2 | 584.7 | 79 | 7427 | 23077 | 0 |  |
| BANKEX | 2026-10-12 | 1 | 2 | 585 | 76 | 7672 | 23088 | 0 |  |
| BANKEX | 2026-10-13 | 1 | 2 | 585 | 83 | 7077 | 23089 | 0 |  |
| BANKEX | 2026-10-14 | 1 | 2 | 585.3 | 81 | 7224 | 23100 | 0 |  |
| BANKEX | 2026-10-15 | 1 | 2 | 585.3 | 76 | 7734 | 23100 | 0 |  |
| BANKEX | 2026-10-16 | 1 | 2 | 584.8 | 71 | 8197 | 23083 | 0 |  |
| BANKEX | 2026-10-19 | 1 | 2 | 572.7 | 68 | 8447 | 22603 | 0 |  |
| BANKEX | 2026-10-21 | 1 | 2 | 585 | 82 | 7115 | 23089 | 0 |  |
| BANKEX | 2026-10-22 | 1 | 2 | 584.6 | 95 | 6169 | 23073 | 0 |  |
| BANKEX | 2026-10-23 | 1 | 2 | 584.7 | 83 | 7064 | 23078 | 0 |  |
| BANKEX | 2026-10-26 | 1 | 2 | 585.3 | 84 | 6932 | 23100 | 0 |  |
| BANKEX | 2026-10-27 | 1 | 2 | 585.3 | 89 | 6566 | 23100 | 0 |  |
| BANKEX | 2026-10-28 | 1 | 2 | 585.3 | 128 | 4569 | 23100 | 0 |  |
| BANKEX | 2026-10-29 | 1 | 2 | 585 | 151 | 3872 | 23089 | 0 |  |
| BANKNIFTY | 2026-07-23 | 1 | 1 | 554 | 202 | 2745 | 22594 | 0 | yes |
| BANKNIFTY | 2026-07-24 | 1 | 1 | 572.8 | 187 | 3071 | 23362 | 0 | yes |
| BANKNIFTY | 2026-07-27 | 1 | 1 | 486.6 | 321 | 1517 | 19846 | 0 | yes |
| BANKNIFTY | 2026-07-28 | 1 | 1 | 578.2 | 198 | 2919 | 23582 | 0 | yes |
| BANKNIFTY | 2026-07-29 | 1 | 1 | 576.6 | 188 | 3065 | 23516 | 0 | yes |
| BANKNIFTY | 2026-07-30 | 1 | 1 | 576.6 | 220 | 2618 | 23516 | 0 | yes |
| BANKNIFTY | 2026-07-31 | 1 | 1 | 576.5 | 148 | 3903 | 23513 | 0 | yes |
| BANKNIFTY | 2026-08-03 | 1 | 1 | 591 | 203 | 2910 | 24101 | 0 | yes |
| BANKNIFTY | 2026-08-04 | 1 | 1 | 575.7 | 178 | 3230 | 23478 | 0 | yes |
| BANKNIFTY | 2026-08-05 | 1 | 1 | 485.6 | 155 | 3131 | 19804 | 0 | yes |
| BANKNIFTY | 2026-08-06 | 1 | 1 | 441.7 | 134 | 3284 | 18014 | 0 | yes |
| BANKNIFTY | 2026-08-07 | 1 | 1 | 576.4 | 193 | 2987 | 23506 | 0 | yes |
| BANKNIFTY | 2026-08-10 | 1 | 1 | 473.1 | 148 | 3205 | 19295 | 0 | yes |
| BANKNIFTY | 2026-08-11 | 1 | 1 | 510.4 | 162 | 3151 | 20814 | 0 | yes |
| BANKNIFTY | 2026-08-12 | 1 | 1 | 549.9 | 196 | 2799 | 22425 | 0 | yes |
| BANKNIFTY | 2026-08-13 | 1 | 1 | 535 | 172 | 3105 | 21818 | 0 | yes |
| BANKNIFTY | 2026-08-14 | 1 | 1 | 540.8 | 191 | 2832 | 22055 | 0 | yes |
| BANKNIFTY | 2026-08-17 | 1 | 1 | 546.6 | 197 | 2777 | 22292 | 0 | yes |
| BANKNIFTY | 2026-08-18 | 1 | 1 | 560.2 | 188 | 2978 | 22847 | 0 | yes |
| BANKNIFTY | 2026-08-19 | 1 | 1 | 556.7 | 203 | 2745 | 22704 | 0 | yes |
| BANKNIFTY | 2026-08-20 | 1 | 1 | 556.1 | 180 | 3097 | 22680 | 0 | yes |
| BANKNIFTY | 2026-08-21 | 1 | 1 | 562.8 | 192 | 2937 | 22951 | 0 | yes |
| BANKNIFTY | 2026-08-24 | 1 | 1 | 557.8 | 194 | 2877 | 22750 | 0 | yes |
| BANKNIFTY | 2026-08-25 | 1 | 1 | 553.2 | 222 | 2492 | 22560 | 0 | yes |
| BANKNIFTY | 2026-08-26 | 1 | 1 | 559 | 185 | 3017 | 22799 | 0 | yes |
| BANKNIFTY | 2026-08-27 | 1 | 1 | 555.5 | 183 | 3029 | 22655 | 0 | yes |
| BANKNIFTY | 2026-08-28 | 1 | 1 | 483.2 | 171 | 2826 | 19708 | 0 | yes |
| BANKNIFTY | 2026-08-31 | 1 | 1 | 554.3 | 198 | 2806 | 22608 | 0 | yes |
| BANKNIFTY | 2026-09-01 | 1 | 2 | 584.4 | 209 | 2792 | 23067 | 0 |  |
| BANKNIFTY | 2026-09-02 | 1 | 2 | 585 | 209 | 2797 | 23089 | 0 |  |
| BANKNIFTY | 2026-09-03 | 1 | 2 | 583.8 | 195 | 3000 | 23042 | 0 |  |
| BANKNIFTY | 2026-09-04 | 1 | 2 | 584.4 | 178 | 3280 | 23065 | 0 |  |
| BANKNIFTY | 2026-09-07 | 1 | 2 | 584.4 | 230 | 2542 | 23066 | 0 |  |
| BANKNIFTY | 2026-09-08 | 1 | 2 | 585.1 | 178 | 3279 | 23094 | 0 |  |
| BANKNIFTY | 2026-09-09 | 1 | 2 | 585 | 197 | 2968 | 23089 | 0 |  |
| BANKNIFTY | 2026-09-10 | 1 | 2 | 585 | 184 | 3175 | 23089 | 0 |  |
| BANKNIFTY | 2026-09-11 | 1 | 2 | 585 | 197 | 2970 | 23088 | 0 |  |
| BANKNIFTY | 2026-09-15 | 1 | 2 | 585.3 | 213 | 2748 | 23100 | 0 |  |
| BANKNIFTY | 2026-09-16 | 1 | 2 | 585 | 202 | 2891 | 23089 | 0 |  |
| BANKNIFTY | 2026-09-17 | 1 | 2 | 584.6 | 204 | 2862 | 23074 | 0 |  |
| BANKNIFTY | 2026-09-18 | 1 | 2 | 585 | 179 | 3267 | 23089 | 0 |  |
| BANKNIFTY | 2026-09-21 | 1 | 2 | 585 | 183 | 3192 | 23089 | 0 |  |
| BANKNIFTY | 2026-09-22 | 1 | 2 | 585.3 | 188 | 3117 | 23100 | 0 |  |
| BANKNIFTY | 2026-09-23 | 1 | 2 | 576.9 | 194 | 2971 | 22769 | 0 |  |
| BANKNIFTY | 2026-09-24 | 1 | 2 | 585.3 | 207 | 2828 | 23100 | 0 |  |
| BANKNIFTY | 2026-09-25 | 1 | 2 | 585 | 238 | 2458 | 23088 | 0 |  |
| BANKNIFTY | 2026-09-28 | 1 | 2 | 585.3 | 226 | 2588 | 23100 | 0 |  |
| BANKNIFTY | 2026-09-29 | 1 | 2 | 585.3 | 213 | 2751 | 23100 | 0 |  |
| BANKNIFTY | 2026-09-30 | 1 | 2 | 585 | 212 | 2762 | 23088 | 0 |  |
| BANKNIFTY | 2026-10-01 | 1 | 2 | 585 | 209 | 2797 | 23089 | 0 |  |
| BANKNIFTY | 2026-10-05 | 1 | 2 | 585.2 | 212 | 2759 | 23099 | 0 |  |
| BANKNIFTY | 2026-10-06 | 1 | 2 | 584.6 | 192 | 3049 | 23074 | 0 |  |
| BANKNIFTY | 2026-10-07 | 1 | 2 | 585 | 239 | 2448 | 23089 | 0 |  |
| BANKNIFTY | 2026-10-08 | 1 | 2 | 585 | 223 | 2623 | 23088 | 0 |  |
| BANKNIFTY | 2026-10-09 | 1 | 2 | 584.7 | 199 | 2944 | 23077 | 0 |  |
| BANKNIFTY | 2026-10-12 | 1 | 2 | 585 | 205 | 2858 | 23088 | 0 |  |
| BANKNIFTY | 2026-10-13 | 1 | 2 | 585 | 214 | 2734 | 23089 | 0 |  |
| BANKNIFTY | 2026-10-14 | 1 | 2 | 585.3 | 230 | 2541 | 23100 | 0 |  |
| BANKNIFTY | 2026-10-15 | 1 | 2 | 585.3 | 210 | 2790 | 23100 | 0 |  |
| BANKNIFTY | 2026-10-16 | 1 | 2 | 584.8 | 233 | 2513 | 23083 | 0 |  |
| BANKNIFTY | 2026-10-19 | 1 | 2 | 572.7 | 219 | 2618 | 22603 | 0 |  |
| BANKNIFTY | 2026-10-21 | 1 | 2 | 585 | 229 | 2552 | 23089 | 0 |  |
| BANKNIFTY | 2026-10-22 | 1 | 2 | 584.6 | 235 | 2486 | 23073 | 0 |  |
| BANKNIFTY | 2026-10-23 | 1 | 2 | 584.7 | 257 | 2275 | 23078 | 0 |  |
| BANKNIFTY | 2026-10-26 | 1 | 2 | 585.3 | 263 | 2224 | 23100 | 0 |  |
| BANKNIFTY | 2026-10-27 | 1 | 2 | 585.3 | 207 | 2829 | 23100 | 0 |  |
| BANKNIFTY | 2026-10-28 | 1 | 2 | 585.3 | 222 | 2638 | 23100 | 0 |  |
| BANKNIFTY | 2026-10-29 | 1 | 2 | 585 | 206 | 2847 | 23089 | 0 |  |
| FINNIFTY | 2026-07-23 | 1 | 1 | 554 | 135 | 4118 | 22594 | 0 | yes |
| FINNIFTY | 2026-07-24 | 1 | 1 | 572.8 | 87 | 6570 | 23362 | 0 | yes |
| FINNIFTY | 2026-07-27 | 1 | 1 | 486.6 | 107 | 4567 | 19846 | 0 | yes |
| FINNIFTY | 2026-07-28 | 1 | 1 | 578.2 | 136 | 4247 | 23582 | 0 | yes |
| FINNIFTY | 2026-07-29 | 1 | 1 | 571 | 110 | 5194 | 23516 | 0 | yes |
| FINNIFTY | 2026-07-30 | 1 | 1 | 559.7 | 98 | 5720 | 23516 | 0 | yes |
| FINNIFTY | 2026-07-31 | 1 | 1 | 550.9 | 80 | 6882 | 13576 | 9937 | yes |
| FINNIFTY | 2026-08-03 | 1 | 1 | 534.2 | 93 | 5752 | 7723 | 16378 | yes |
| FINNIFTY | 2026-08-04 | 1 | 1 | 525 | 98 | 5354 | 5 | 23473 | yes |
| FINNIFTY | 2026-08-05 | 1 | 1 | 452.3 | 73 | 6168 | 19804 | 0 | yes |
| FINNIFTY | 2026-08-06 | 1 | 1 | 411.4 | 84 | 4922 | 18014 | 0 | yes |
| FINNIFTY | 2026-08-07 | 1 | 1 | 553.8 | 106 | 5215 | 23506 | 0 | yes |
| FINNIFTY | 2026-08-10 | 1 | 1 | 473.1 | 88 | 5386 | 19295 | 0 | yes |
| FINNIFTY | 2026-08-11 | 1 | 1 | 510.4 | 76 | 6692 | 20814 | 0 | yes |
| FINNIFTY | 2026-08-12 | 1 | 1 | 549.9 | 93 | 5921 | 22425 | 0 | yes |
| FINNIFTY | 2026-08-13 | 1 | 1 | 535 | 102 | 5224 | 21818 | 0 | yes |
| FINNIFTY | 2026-08-14 | 1 | 1 | 540.8 | 102 | 5294 | 22055 | 0 | yes |
| FINNIFTY | 2026-08-17 | 1 | 1 | 546.6 | 140 | 3904 | 22292 | 0 | yes |
| FINNIFTY | 2026-08-18 | 1 | 1 | 560.2 | 120 | 4686 | 22847 | 0 | yes |
| FINNIFTY | 2026-08-19 | 1 | 1 | 556.7 | 140 | 3980 | 22704 | 0 | yes |
| FINNIFTY | 2026-08-20 | 1 | 1 | 556.1 | 106 | 5242 | 22680 | 0 | yes |
| FINNIFTY | 2026-08-21 | 1 | 1 | 562.8 | 108 | 5190 | 22951 | 0 | yes |
| FINNIFTY | 2026-08-24 | 1 | 1 | 557.8 | 105 | 5314 | 22750 | 0 | yes |
| FINNIFTY | 2026-08-25 | 1 | 1 | 553.2 | 116 | 4787 | 22560 | 0 | yes |
| FINNIFTY | 2026-08-26 | 1 | 1 | 493.4 | 72 | 6888 | 22799 | 0 | yes |
| FINNIFTY | 2026-08-27 | 1 | 1 | 501.1 | 64 | 7799 | 22655 | 0 | yes |
| FINNIFTY | 2026-08-28 | 1 | 1 | 435.9 | 57 | 7641 | 19708 | 0 | yes |
| FINNIFTY | 2026-08-31 | 2 | 1 | 494.6 | 85 | 5849 | 17670 | 4938 | yes |
| FINNIFTY | 2026-09-01 | 1 | 2 | 521.5 | 71 | 7327 | 23067 | 0 |  |
| FINNIFTY | 2026-09-02 | 1 | 2 | 499.1 | 72 | 6933 | 23089 | 0 |  |
| FINNIFTY | 2026-09-03 | 1 | 2 | 538.1 | 72 | 7435 | 23042 | 0 |  |
| FINNIFTY | 2026-09-04 | 1 | 2 | 544.3 | 79 | 6858 | 23065 | 0 |  |
| FINNIFTY | 2026-09-07 | 1 | 2 | 550.1 | 79 | 6955 | 23066 | 0 |  |
| FINNIFTY | 2026-09-08 | 1 | 2 | 533.6 | 74 | 7189 | 23094 | 0 |  |
| FINNIFTY | 2026-09-09 | 1 | 2 | 504.8 | 78 | 6458 | 23089 | 0 |  |
| FINNIFTY | 2026-09-10 | 1 | 2 | 516.3 | 76 | 6821 | 23089 | 0 |  |
| FINNIFTY | 2026-09-11 | 1 | 2 | 499.1 | 81 | 6176 | 23088 | 0 |  |
| FINNIFTY | 2026-09-15 | 1 | 2 | 585.3 | 83 | 7078 | 23100 | 0 |  |
| FINNIFTY | 2026-09-16 | 1 | 2 | 585 | 96 | 6120 | 23089 | 0 |  |
| FINNIFTY | 2026-09-17 | 1 | 2 | 584.6 | 87 | 6733 | 23074 | 0 |  |
| FINNIFTY | 2026-09-18 | 1 | 2 | 585 | 86 | 6803 | 23089 | 0 |  |
| FINNIFTY | 2026-09-21 | 1 | 2 | 585 | 89 | 6593 | 23089 | 0 |  |
| FINNIFTY | 2026-09-22 | 1 | 2 | 585.3 | 99 | 5883 | 23100 | 0 |  |
| FINNIFTY | 2026-09-23 | 1 | 2 | 576.9 | 105 | 5484 | 22769 | 0 |  |
| FINNIFTY | 2026-09-24 | 1 | 2 | 585.3 | 105 | 5560 | 23100 | 0 |  |
| FINNIFTY | 2026-09-25 | 1 | 2 | 579.2 | 104 | 5557 | 23088 | 0 |  |
| FINNIFTY | 2026-09-28 | 1 | 2 | 585.3 | 119 | 4924 | 23100 | 0 |  |
| FINNIFTY | 2026-09-29 | 1 | 2 | 573.8 | 144 | 3994 | 23100 | 0 |  |
| FINNIFTY | 2026-09-30 | 1 | 2 | 516.2 | 73 | 7069 | 23088 | 0 |  |
| FINNIFTY | 2026-10-01 | 1 | 2 | 522 | 81 | 6475 | 23089 | 0 |  |
| FINNIFTY | 2026-10-05 | 1 | 2 | 545.1 | 96 | 5668 | 23099 | 0 |  |
| FINNIFTY | 2026-10-06 | 1 | 2 | 544.5 | 92 | 5948 | 23074 | 0 |  |
| FINNIFTY | 2026-10-07 | 1 | 2 | 562.1 | 116 | 4855 | 23089 | 0 |  |
| FINNIFTY | 2026-10-08 | 1 | 2 | 562.1 | 117 | 4796 | 23088 | 0 |  |
| FINNIFTY | 2026-10-09 | 1 | 2 | 538.9 | 115 | 4698 | 23077 | 0 |  |
| FINNIFTY | 2026-10-12 | 1 | 2 | 573.5 | 105 | 5447 | 23088 | 0 |  |
| FINNIFTY | 2026-10-13 | 1 | 2 | 556.4 | 87 | 6374 | 23089 | 0 |  |
| FINNIFTY | 2026-10-14 | 1 | 2 | 585.3 | 113 | 5162 | 23100 | 0 |  |
| FINNIFTY | 2026-10-15 | 1 | 2 | 573.8 | 113 | 5066 | 23100 | 0 |  |
| FINNIFTY | 2026-10-16 | 1 | 2 | 584.8 | 126 | 4633 | 23083 | 0 |  |
| FINNIFTY | 2026-10-19 | 1 | 2 | 572.7 | 115 | 4977 | 22603 | 0 |  |
| FINNIFTY | 2026-10-21 | 1 | 2 | 585 | 132 | 4424 | 23089 | 0 |  |
| FINNIFTY | 2026-10-22 | 1 | 2 | 584.6 | 122 | 4772 | 23073 | 0 |  |
| FINNIFTY | 2026-10-23 | 1 | 2 | 584.7 | 125 | 4691 | 23078 | 0 |  |
| FINNIFTY | 2026-10-26 | 1 | 2 | 585.3 | 121 | 4853 | 23100 | 0 |  |
| FINNIFTY | 2026-10-27 | 1 | 2 | 585.3 | 117 | 5008 | 23100 | 0 |  |
| FINNIFTY | 2026-10-28 | 1 | 2 | 510.8 | 70 | 7302 | 23100 | 0 |  |
| FINNIFTY | 2026-10-29 | 1 | 2 | 527.7 | 82 | 6426 | 23089 | 0 |  |
| MIDCPNIFTY | 2026-08-10 | 1 | 1 | 473.1 | 103 | 4586 | 19295 | 0 | yes |
| MIDCPNIFTY | 2026-08-11 | 1 | 1 | 508.6 | 90 | 5645 | 5289 | 15525 | yes |
| MIDCPNIFTY | 2026-08-12 | 1 | 1 | 549.1 | 106 | 5200 | 3034 | 19391 | yes |
| MIDCPNIFTY | 2026-08-13 | 1 | 1 | 519.1 | 90 | 5752 | 3355 | 18463 | yes |
| MIDCPNIFTY | 2026-08-14 | 1 | 1 | 535.1 | 94 | 5668 | 5 | 22050 | yes |
| MIDCPNIFTY | 2026-08-17 | 1 | 1 | 546.6 | 103 | 5286 | 22292 | 0 | yes |
| MIDCPNIFTY | 2026-08-18 | 1 | 1 | 560.2 | 93 | 6009 | 22847 | 0 | yes |
| MIDCPNIFTY | 2026-08-19 | 1 | 1 | 556.7 | 146 | 3803 | 22704 | 0 | yes |
| MIDCPNIFTY | 2026-08-20 | 1 | 1 | 556.1 | 150 | 3714 | 22680 | 0 | yes |
| MIDCPNIFTY | 2026-08-21 | 1 | 1 | 562.8 | 130 | 4313 | 22951 | 0 | yes |
| MIDCPNIFTY | 2026-08-24 | 1 | 1 | 557.8 | 128 | 4374 | 22750 | 0 | yes |
| MIDCPNIFTY | 2026-08-25 | 1 | 1 | 553.2 | 136 | 4065 | 22560 | 0 | yes |
| MIDCPNIFTY | 2026-08-26 | 1 | 1 | 542.6 | 80 | 6741 | 5 | 22794 | yes |
| MIDCPNIFTY | 2026-08-27 | 1 | 1 | 553.4 | 90 | 6138 | 8697 | 13958 | yes |
| MIDCPNIFTY | 2026-08-28 | 1 | 1 | 480.4 | 79 | 6108 | 11725 | 7983 | yes |
| MIDCPNIFTY | 2026-08-31 | 1 | 1 | 554.3 | 128 | 4335 | 22608 | 0 | yes |
| MIDCPNIFTY | 2026-09-01 | 1 | 2 | 584.4 | 117 | 5015 | 23067 | 0 |  |
| MIDCPNIFTY | 2026-09-02 | 1 | 2 | 585 | 123 | 4772 | 23089 | 0 |  |
| MIDCPNIFTY | 2026-09-03 | 1 | 2 | 583.8 | 118 | 4965 | 23042 | 0 |  |
| MIDCPNIFTY | 2026-09-04 | 1 | 2 | 584.4 | 118 | 4934 | 23065 | 0 |  |
| MIDCPNIFTY | 2026-09-07 | 1 | 2 | 584.4 | 98 | 5947 | 23066 | 0 |  |
| MIDCPNIFTY | 2026-09-08 | 1 | 2 | 585.1 | 99 | 5940 | 23094 | 0 |  |
| MIDCPNIFTY | 2026-09-09 | 1 | 2 | 585 | 107 | 5455 | 23089 | 0 |  |
| MIDCPNIFTY | 2026-09-10 | 1 | 2 | 585 | 103 | 5670 | 23089 | 0 |  |
| MIDCPNIFTY | 2026-09-11 | 1 | 2 | 585 | 118 | 4974 | 23088 | 0 |  |
| MIDCPNIFTY | 2026-09-15 | 1 | 2 | 585.3 | 112 | 5203 | 23100 | 0 |  |
| MIDCPNIFTY | 2026-09-16 | 1 | 2 | 585 | 127 | 4607 | 23089 | 0 |  |
| MIDCPNIFTY | 2026-09-17 | 1 | 2 | 584.6 | 123 | 4744 | 23074 | 0 |  |
| MIDCPNIFTY | 2026-09-18 | 1 | 2 | 585 | 119 | 4918 | 23089 | 0 |  |
| MIDCPNIFTY | 2026-09-21 | 1 | 2 | 585 | 111 | 5292 | 23089 | 0 |  |
| MIDCPNIFTY | 2026-09-22 | 1 | 2 | 585.3 | 115 | 5084 | 23100 | 0 |  |
| MIDCPNIFTY | 2026-09-23 | 1 | 2 | 576.9 | 136 | 4251 | 22769 | 0 |  |
| MIDCPNIFTY | 2026-09-24 | 1 | 2 | 585.3 | 175 | 3345 | 23100 | 0 |  |
| MIDCPNIFTY | 2026-09-25 | 1 | 2 | 585 | 160 | 3663 | 23088 | 0 |  |
| MIDCPNIFTY | 2026-09-28 | 1 | 2 | 585.3 | 176 | 3334 | 23100 | 0 |  |
| MIDCPNIFTY | 2026-09-29 | 1 | 2 | 585.3 | 204 | 2863 | 23100 | 0 |  |
| MIDCPNIFTY | 2026-09-30 | 1 | 2 | 585 | 173 | 3384 | 23088 | 0 |  |
| MIDCPNIFTY | 2026-10-01 | 1 | 2 | 585 | 125 | 4682 | 23089 | 0 |  |
| MIDCPNIFTY | 2026-10-05 | 1 | 2 | 585.2 | 102 | 5721 | 23099 | 0 |  |
| MIDCPNIFTY | 2026-10-06 | 1 | 2 | 584.6 | 100 | 5855 | 23074 | 0 |  |
| MIDCPNIFTY | 2026-10-07 | 1 | 2 | 585 | 107 | 5445 | 23089 | 0 |  |
| MIDCPNIFTY | 2026-10-08 | 1 | 2 | 585 | 123 | 4767 | 23088 | 0 |  |
| MIDCPNIFTY | 2026-10-09 | 1 | 2 | 584.7 | 133 | 4382 | 23077 | 0 |  |
| MIDCPNIFTY | 2026-10-12 | 1 | 2 | 585 | 127 | 4594 | 23088 | 0 |  |
| MIDCPNIFTY | 2026-10-13 | 1 | 2 | 585 | 126 | 4630 | 23089 | 0 |  |
| MIDCPNIFTY | 2026-10-14 | 1 | 2 | 585.3 | 133 | 4397 | 23100 | 0 |  |
| MIDCPNIFTY | 2026-10-15 | 1 | 2 | 585.3 | 124 | 4704 | 23100 | 0 |  |
| MIDCPNIFTY | 2026-10-16 | 1 | 2 | 584.8 | 114 | 5133 | 23083 | 0 |  |
| MIDCPNIFTY | 2026-10-19 | 1 | 2 | 572.7 | 124 | 4630 | 22603 | 0 |  |
| MIDCPNIFTY | 2026-10-21 | 1 | 2 | 585 | 162 | 3619 | 23089 | 0 |  |
| MIDCPNIFTY | 2026-10-22 | 1 | 2 | 584.6 | 165 | 3534 | 23073 | 0 |  |
| MIDCPNIFTY | 2026-10-23 | 1 | 2 | 584.7 | 171 | 3413 | 23078 | 0 |  |
| MIDCPNIFTY | 2026-10-26 | 1 | 2 | 585.3 | 182 | 3217 | 23100 | 0 |  |
| MIDCPNIFTY | 2026-10-27 | 1 | 2 | 585.3 | 154 | 3789 | 23100 | 0 |  |
| MIDCPNIFTY | 2026-10-28 | 1 | 2 | 585.3 | 108 | 5419 | 23100 | 0 |  |
| MIDCPNIFTY | 2026-10-29 | 1 | 2 | 585 | 108 | 5415 | 23089 | 0 |  |
| NIFTY | 2026-07-23 | 1 | 1 | 543.2 | 207 | 2619 | 22594 | 0 | yes |
| NIFTY | 2026-07-24 | 1 | 1 | 572.8 | 138 | 4156 | 23362 | 0 | yes |
| NIFTY | 2026-07-27 | 1 | 1 | 472.3 | 182 | 2602 | 19846 | 0 | yes |
| NIFTY | 2026-07-28 | 1 | 1 | 554.5 | 187 | 2963 | 14997 | 8585 | yes |
| NIFTY | 2026-07-29 | 1 | 1 | 508.9 | 201 | 2534 | 23516 | 0 | yes |
| NIFTY | 2026-07-30 | 1 | 1 | 469.4 | 172 | 2726 | 23516 | 0 | yes |
| NIFTY | 2026-07-31 | 1 | 1 | 481.2 | 127 | 3786 | 13576 | 9937 | yes |
| NIFTY | 2026-08-03 | 1 | 1 | 501.7 | 207 | 2425 | 7723 | 16378 | yes |
| NIFTY | 2026-08-04 | 1 | 1 | 575.7 | 191 | 3009 | 5 | 23473 | yes |
| NIFTY | 2026-08-05 | 1 | 1 | 485.6 | 163 | 2977 | 19804 | 0 | yes |
| NIFTY | 2026-08-06 | 1 | 1 | 441.7 | 134 | 3291 | 18014 | 0 | yes |
| NIFTY | 2026-08-07 | 1 | 1 | 576.4 | 197 | 2931 | 23506 | 0 | yes |
| NIFTY | 2026-08-10 | 1 | 1 | 473.1 | 154 | 3074 | 19295 | 0 | yes |
| NIFTY | 2026-08-11 | 1 | 1 | 510.4 | 166 | 3069 | 20814 | 0 | yes |
| NIFTY | 2026-08-12 | 1 | 1 | 535.2 | 178 | 2999 | 3034 | 19391 | yes |
| NIFTY | 2026-08-13 | 1 | 1 | 520.8 | 175 | 2972 | 6544 | 15274 | yes |
| NIFTY | 2026-08-14 | 1 | 1 | 521.2 | 175 | 2977 | 6443 | 15612 | yes |
| NIFTY | 2026-08-17 | 1 | 1 | 525.8 | 231 | 2279 | 12454 | 9838 | yes |
| NIFTY | 2026-08-18 | 1 | 1 | 528.3 | 175 | 3025 | 5348 | 17499 | yes |
| NIFTY | 2026-08-19 | 1 | 1 | 556.7 | 203 | 2740 | 22704 | 0 | yes |
| NIFTY | 2026-08-20 | 1 | 1 | 556.1 | 183 | 3037 | 22680 | 0 | yes |
| NIFTY | 2026-08-21 | 1 | 1 | 562.8 | 202 | 2792 | 22951 | 0 | yes |
| NIFTY | 2026-08-24 | 1 | 1 | 557.8 | 201 | 2772 | 22750 | 0 | yes |
| NIFTY | 2026-08-25 | 1 | 1 | 553.2 | 183 | 3022 | 22560 | 0 | yes |
| NIFTY | 2026-08-26 | 1 | 1 | 537.1 | 192 | 2797 | 5 | 22794 | yes |
| NIFTY | 2026-08-27 | 1 | 1 | 524 | 181 | 2892 | 5 | 22650 | yes |
| NIFTY | 2026-08-28 | 1 | 1 | 448.9 | 178 | 2523 | 14656 | 5052 | yes |
| NIFTY | 2026-08-31 | 2 | 1 | 504.3 | 186 | 2706 | 13136 | 9472 | yes |
| NIFTY | 2026-09-01 | 1 | 2 | 538.7 | 222 | 2427 | 23067 | 0 |  |
| NIFTY | 2026-09-02 | 1 | 2 | 476.2 | 215 | 2213 | 23089 | 0 |  |
| NIFTY | 2026-09-03 | 1 | 2 | 498.1 | 189 | 2629 | 23042 | 0 |  |
| NIFTY | 2026-09-04 | 1 | 2 | 504.3 | 199 | 2538 | 23065 | 0 |  |
| NIFTY | 2026-09-07 | 1 | 2 | 504.3 | 195 | 2590 | 23066 | 0 |  |
| NIFTY | 2026-09-08 | 1 | 2 | 493.5 | 188 | 2630 | 23094 | 0 |  |
| NIFTY | 2026-09-09 | 1 | 2 | 481.9 | 194 | 2479 | 23089 | 0 |  |
| NIFTY | 2026-09-10 | 1 | 2 | 499.1 | 176 | 2836 | 23089 | 0 |  |
| NIFTY | 2026-09-11 | 1 | 2 | 476.2 | 206 | 2313 | 23088 | 0 |  |
| NIFTY | 2026-09-15 | 1 | 2 | 522.2 | 191 | 2737 | 23100 | 0 |  |
| NIFTY | 2026-09-16 | 1 | 2 | 510.5 | 197 | 2587 | 23089 | 0 |  |
| NIFTY | 2026-09-17 | 1 | 2 | 510.2 | 213 | 2398 | 23074 | 0 |  |
| NIFTY | 2026-09-18 | 1 | 2 | 527.7 | 196 | 2693 | 23089 | 0 |  |
| NIFTY | 2026-09-21 | 1 | 2 | 527.7 | 205 | 2577 | 23089 | 0 |  |
| NIFTY | 2026-09-22 | 1 | 2 | 539.4 | 183 | 2949 | 23100 | 0 |  |
| NIFTY | 2026-09-23 | 1 | 2 | 551.3 | 225 | 2449 | 22769 | 0 |  |
| NIFTY | 2026-09-24 | 1 | 2 | 539.4 | 207 | 2607 | 23100 | 0 |  |
| NIFTY | 2026-09-25 | 1 | 2 | 579.2 | 218 | 2653 | 23088 | 0 |  |
| NIFTY | 2026-09-28 | 1 | 2 | 579.5 | 232 | 2497 | 23100 | 0 |  |
| NIFTY | 2026-09-29 | 1 | 2 | 579.5 | 200 | 2893 | 23100 | 0 |  |
| NIFTY | 2026-09-30 | 1 | 2 | 544.9 | 207 | 2636 | 23088 | 0 |  |
| NIFTY | 2026-10-01 | 1 | 2 | 533.4 | 212 | 2521 | 23089 | 0 |  |
| NIFTY | 2026-10-05 | 1 | 2 | 585.2 | 208 | 2807 | 23099 | 0 |  |
| NIFTY | 2026-10-06 | 1 | 2 | 584.6 | 187 | 3120 | 23074 | 0 |  |
| NIFTY | 2026-10-07 | 1 | 2 | 585 | 199 | 2935 | 23089 | 0 |  |
| NIFTY | 2026-10-08 | 1 | 2 | 585 | 215 | 2719 | 23088 | 0 |  |
| NIFTY | 2026-10-09 | 1 | 2 | 556.1 | 200 | 2778 | 23077 | 0 |  |
| NIFTY | 2026-10-12 | 1 | 2 | 585 | 205 | 2849 | 23088 | 0 |  |
| NIFTY | 2026-10-13 | 1 | 2 | 562.1 | 215 | 2610 | 23089 | 0 |  |
| NIFTY | 2026-10-14 | 1 | 2 | 585.3 | 225 | 2599 | 23100 | 0 |  |
| NIFTY | 2026-10-15 | 1 | 2 | 585.3 | 251 | 2331 | 23100 | 0 |  |
| NIFTY | 2026-10-16 | 1 | 2 | 544.8 | 241 | 2257 | 23083 | 0 |  |
| NIFTY | 2026-10-19 | 1 | 2 | 522.2 | 246 | 2126 | 22603 | 0 |  |
| NIFTY | 2026-10-21 | 1 | 2 | 585 | 237 | 2466 | 23089 | 0 |  |
| NIFTY | 2026-10-22 | 1 | 2 | 584.6 | 225 | 2595 | 23073 | 0 |  |
| NIFTY | 2026-10-23 | 1 | 2 | 584.7 | 260 | 2246 | 23078 | 0 |  |
| NIFTY | 2026-10-26 | 1 | 2 | 579.5 | 240 | 2411 | 23100 | 0 |  |
| NIFTY | 2026-10-27 | 1 | 2 | 585.3 | 207 | 2832 | 23100 | 0 |  |
| NIFTY | 2026-10-28 | 1 | 2 | 585.3 | 231 | 2529 | 23100 | 0 |  |
| NIFTY | 2026-10-29 | 1 | 2 | 585 | 205 | 2853 | 23089 | 0 |  |
| SENSEX | 2026-07-23 | 1 | 1 | 554 | 261 | 2123 | 22594 | 0 | yes |
| SENSEX | 2026-07-24 | 1 | 1 | 572.8 | 171 | 3349 | 23362 | 0 | yes |
| SENSEX | 2026-07-27 | 1 | 1 | 486.6 | 240 | 2029 | 19846 | 0 | yes |
| SENSEX | 2026-07-28 | 1 | 1 | 578.2 | 244 | 2369 | 23582 | 0 | yes |
| SENSEX | 2026-07-29 | 1 | 1 | 576.6 | 255 | 2262 | 23516 | 0 | yes |
| SENSEX | 2026-07-30 | 1 | 1 | 576.6 | 259 | 2229 | 23516 | 0 | yes |
| SENSEX | 2026-07-31 | 1 | 1 | 576.5 | 151 | 3819 | 23513 | 0 | yes |
| SENSEX | 2026-08-03 | 1 | 1 | 591 | 263 | 2243 | 24101 | 0 | yes |
| SENSEX | 2026-08-04 | 1 | 1 | 575.7 | 312 | 1848 | 5 | 23473 | yes |
| SENSEX | 2026-08-05 | 1 | 1 | 485.6 | 330 | 1471 | 5 | 19799 | yes |
| SENSEX | 2026-08-06 | 1 | 1 | 441.7 | 215 | 2058 | 18014 | 0 | yes |
| SENSEX | 2026-08-07 | 1 | 1 | 576.4 | 286 | 2013 | 23506 | 0 | yes |
| SENSEX | 2026-08-10 | 1 | 1 | 473.1 | 219 | 2163 | 19295 | 0 | yes |
| SENSEX | 2026-08-11 | 1 | 1 | 510.4 | 223 | 2289 | 20814 | 0 | yes |
| SENSEX | 2026-08-12 | 1 | 1 | 549.9 | 249 | 2206 | 22425 | 0 | yes |
| SENSEX | 2026-08-13 | 1 | 1 | 535 | 248 | 2161 | 21818 | 0 | yes |
| SENSEX | 2026-08-14 | 1 | 1 | 540.8 | 223 | 2427 | 22055 | 0 | yes |
| SENSEX | 2026-08-17 | 1 | 1 | 546.6 | 242 | 2255 | 22292 | 0 | yes |
| SENSEX | 2026-08-18 | 1 | 1 | 560.2 | 215 | 2609 | 22847 | 0 | yes |
| SENSEX | 2026-08-19 | 1 | 1 | 556.7 | 256 | 2177 | 22704 | 0 | yes |
| SENSEX | 2026-08-20 | 1 | 1 | 556.1 | 279 | 1995 | 22680 | 0 | yes |
| SENSEX | 2026-08-21 | 1 | 1 | 562.8 | 321 | 1753 | 22951 | 0 | yes |
| SENSEX | 2026-08-24 | 1 | 1 | 557.8 | 248 | 2253 | 22750 | 0 | yes |
| SENSEX | 2026-08-25 | 1 | 1 | 553.2 | 233 | 2372 | 22560 | 0 | yes |
| SENSEX | 2026-08-26 | 1 | 1 | 559 | 266 | 2103 | 22799 | 0 | yes |
| SENSEX | 2026-08-27 | 1 | 1 | 555.5 | 250 | 2224 | 22655 | 0 | yes |
| SENSEX | 2026-08-28 | 1 | 1 | 483.2 | 230 | 2100 | 19708 | 0 | yes |
| SENSEX | 2026-08-31 | 1 | 1 | 554.3 | 238 | 2325 | 22608 | 0 | yes |
| SENSEX | 2026-09-01 | 1 | 2 | 584.4 | 266 | 2199 | 23067 | 0 |  |
| SENSEX | 2026-09-02 | 1 | 2 | 585 | 273 | 2147 | 23089 | 0 |  |
| SENSEX | 2026-09-03 | 1 | 2 | 583.8 | 281 | 2081 | 23042 | 0 |  |
| SENSEX | 2026-09-04 | 1 | 2 | 584.4 | 261 | 2237 | 23065 | 0 |  |
| SENSEX | 2026-09-07 | 1 | 2 | 584.4 | 269 | 2170 | 23066 | 0 |  |
| SENSEX | 2026-09-08 | 1 | 2 | 579.4 | 276 | 2100 | 23094 | 0 |  |
| SENSEX | 2026-09-09 | 1 | 2 | 562.1 | 303 | 1854 | 23089 | 0 |  |
| SENSEX | 2026-09-10 | 1 | 2 | 579.3 | 259 | 2238 | 23089 | 0 |  |
| SENSEX | 2026-09-11 | 1 | 2 | 556.3 | 314 | 1772 | 23088 | 0 |  |
| SENSEX | 2026-09-15 | 1 | 2 | 585.3 | 285 | 2051 | 23100 | 0 |  |
| SENSEX | 2026-09-16 | 1 | 2 | 585 | 284 | 2059 | 23089 | 0 |  |
| SENSEX | 2026-09-17 | 1 | 2 | 584.6 | 289 | 2024 | 23074 | 0 |  |
| SENSEX | 2026-09-18 | 1 | 2 | 585 | 283 | 2067 | 23089 | 0 |  |
| SENSEX | 2026-09-21 | 1 | 2 | 585 | 311 | 1882 | 23089 | 0 |  |
| SENSEX | 2026-09-22 | 1 | 2 | 585.3 | 283 | 2067 | 23100 | 0 |  |
| SENSEX | 2026-09-23 | 1 | 2 | 576.9 | 272 | 2123 | 22769 | 0 |  |
| SENSEX | 2026-09-24 | 1 | 2 | 585.3 | 266 | 2204 | 23100 | 0 |  |
| SENSEX | 2026-09-25 | 1 | 2 | 585 | 317 | 1845 | 23088 | 0 |  |
| SENSEX | 2026-09-28 | 1 | 2 | 585.3 | 327 | 1791 | 23100 | 0 |  |
| SENSEX | 2026-09-29 | 1 | 2 | 585.3 | 295 | 1982 | 23100 | 0 |  |
| SENSEX | 2026-09-30 | 1 | 2 | 585 | 333 | 1759 | 23088 | 0 |  |
| SENSEX | 2026-10-01 | 1 | 2 | 585 | 289 | 2027 | 23089 | 0 |  |
| SENSEX | 2026-10-05 | 1 | 2 | 585.2 | 314 | 1865 | 23099 | 0 |  |
| SENSEX | 2026-10-06 | 1 | 2 | 584.6 | 294 | 1992 | 23074 | 0 |  |
| SENSEX | 2026-10-07 | 1 | 2 | 585 | 287 | 2042 | 23089 | 0 |  |
| SENSEX | 2026-10-08 | 1 | 2 | 585 | 304 | 1926 | 23088 | 0 |  |
| SENSEX | 2026-10-09 | 1 | 2 | 584.7 | 303 | 1932 | 23077 | 0 |  |
| SENSEX | 2026-10-12 | 1 | 2 | 585 | 296 | 1976 | 23088 | 0 |  |
| SENSEX | 2026-10-13 | 1 | 2 | 585 | 287 | 2037 | 23089 | 0 |  |
| SENSEX | 2026-10-14 | 1 | 2 | 585.3 | 306 | 1914 | 23100 | 0 |  |
| SENSEX | 2026-10-15 | 1 | 2 | 585.3 | 333 | 1757 | 23100 | 0 |  |
| SENSEX | 2026-10-16 | 1 | 2 | 584.8 | 290 | 2019 | 23083 | 0 |  |
| SENSEX | 2026-10-19 | 1 | 2 | 572.7 | 330 | 1733 | 22603 | 0 |  |
| SENSEX | 2026-10-21 | 1 | 2 | 585 | 340 | 1723 | 23089 | 0 |  |
| SENSEX | 2026-10-22 | 1 | 2 | 584.6 | 337 | 1732 | 23073 | 0 |  |
| SENSEX | 2026-10-23 | 1 | 2 | 584.7 | 320 | 1830 | 23078 | 0 |  |
| SENSEX | 2026-10-26 | 1 | 2 | 585.3 | 324 | 1808 | 23100 | 0 |  |
| SENSEX | 2026-10-27 | 1 | 2 | 585.3 | 311 | 1883 | 23100 | 0 |  |
| SENSEX | 2026-10-28 | 1 | 2 | 585.3 | 317 | 1847 | 23100 | 0 |  |
| SENSEX | 2026-10-29 | 1 | 2 | 585 | 300 | 1951 | 23089 | 0 |  |

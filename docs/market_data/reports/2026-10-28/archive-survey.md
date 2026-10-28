# The tickvault archive and the VPS, surveyed 2026-10-28

**Written by the planning agent on 2026-10-28, after the close (22:40–23:10 IST), before any code.** Everything here was read over `ssh beonedge` without changing anything on the box. The decompression figures come from a throwaway container (`--rm --network none --read-only --cpus 1 --memory 1g --user 10001:10001`, the archive mounted read-only, image `market-data-dwndr-backend:0.2.1` for its Python `zstandard`). Never rewritten; a later survey gets its own folder.

## 1. The disks

| Mount | Device | Kind | Size | Used | Free |
| --- | --- | --- | --- | --- | --- |
| `/srv/data` (the archive) | `sdc1`, WDC WD23PURZ | HDD (rotational) | 1.8 T | 18 G | 1.7 T |
| `/srv/backup` (the replay store's disk) | `sdd1`, WDC WD23PURZ | HDD (rotational), ext4 `noatime` | 1.8 T | 3.4 G | 1.7 T |
| `/srv/dev_stack` (the stack, images) | `sdb1`, WD Blue SA510 | SSD | 458 G | 759 M | 434 G |

8 cores, 14.9 GiB RAM (10.6 GiB available at the time), 3 GiB swap. `O_DIRECT` reads are refused on these mounts (`dd iflag=direct` fails with "Invalid input"), so the disk speed below is a cold-cache plain read of files not touched since April.

**Sequential read on `/srv/backup`:** 193 MB/s (`2026-03-24_live.bin.zst`, 204 MB, 1.06 s) and 98 MB/s (`2026-04-01_live.bin.zst`, 217 MB, 2.23 s). Call it **100–190 MB/s**.

## 2. The archive

`/srv/data/DATA_DOWNLOADER/ARCHIVE`, owned by uid 10001. Every file is `10001:10001`, mode **0600**: the `beonedge` user can list the archive but reading a file fails with "Permission denied". tickvault's backend runs as uid 10001, so a container with that uid reads it.

| Folder | Files | Size | First | Last |
| --- | --- | --- | --- | --- |
| `STOCKS/` | 67 | 12 G | 2026-07-23 | 2026-10-28 |
| `INDICES/NIFTY/` | 68 | 1.4 G | 2026-07-23 | 2026-10-28 |
| `INDICES/BANKNIFTY/` | 67 | 1.3 G | 2026-07-23 | 2026-10-28 |
| `INDICES/FINNIFTY/` | 68 | 292 M | 2026-07-23 | 2026-10-28 |
| `INDICES/SENSEX/` | 67 | 2.1 G | 2026-07-23 | 2026-10-28 |
| `INDICES/MIDCPNIFTY/` | 55 | 436 M | 2026-08-10 | 2026-10-28 |
| `INDICES/BANKEX/` | 55 | 111 M | 2026-08-10 | 2026-10-28 |
| `INDICES_FnO/` | 55 | 365 M | 2026-08-10 | 2026-10-28 |

502 `.bin.zst` files, about 18 G. The counts differ by a day between folders (68 NIFTY, 67 BANKNIFTY), so a day can be present for one underlying and missing for another; the reader must not assume a common calendar. `STOCKS/` also holds one stray dotfile, `.2026-07-24.bin.zst.no_ohoyh.tmp`, an interrupted archive write; the reader skips dotfiles. `INDICES_FnO/` is flat (one file a day for every index's spot and futures) and is not in tickvault's `storage-layout.md`, which predates it; its schema is in `bin_codec/layout.py` (`IndexFnoHeader`, `IndexFnoFrame`). No `INDICES_HIS/`, `STOCKS_HIS/` or `_instruments/` is in the archive.

## 3. Decompression, one core

The newest day, 2026-10-28, streamed through `zstandard`'s `stream_reader` in 16 MiB reads:

| File | Compressed | Raw | Ratio | Time | Rate |
| --- | --- | --- | --- | --- | --- |
| `INDICES/NIFTY` | 26.4 MB | 585.3 MB | 22.1× | 0.30 s | 1,961 MB/s |
| `INDICES/SENSEX` | 40.8 MB | 585.3 MB | 14.3× | 0.35 s | 1,690 MB/s |
| `INDICES_FnO` | 7.8 MB | 191.3 MB | 24.5× | 0.11 s | 1,674 MB/s |
| `STOCKS` | 213.3 MB | 5,832.9 MB | 27.3× | 2.52 s | 2,312 MB/s |

The zstd frame headers carry **no content size** (tickvault compresses as a stream), so a reader cannot preallocate the exact raw size from the header.

A v2 index frame with 101 strikes is `284 + 248 × 101 = 25,332` bytes plus its 4-byte length, so NIFTY's 585.3 MB is about **23,100 frames**, in line with the operator's "23,300 seconds" a day. Derived, not counted; the reader's first scan will count them.

## 4. What it means for the replay store

- **A raw decompressed cache on this disk would be slower than decompressing.** One STOCKS day is 5.83 GB raw: 31–60 s to read back at 100–190 MB/s, against 1.1–2.2 s to read its 213 MB from the archive disk plus 2.5 s to decompress on one core. For an index day the gap is the same shape: 585 MB raw (3–6 s) against 26 MB (0.3 s to decompress).
- **It would also be large:** the eight folders' 18 G at the measured 14–27× ratios is roughly 250–490 G raw today, and up to about 9.5 G more each trading day (5.8 G of STOCKS, up to six index days of at most 0.59 G, and 0.19 G of F&O), on the order of 2 T a year against 1.7 T free.
- **What pays off instead** is a store that holds the decoded data in the shape a replay reads: by security and by column, on the 1-second grid, in blocks compressed with a codec that decodes faster than the disk reads (LZ4 or zstd at a low level), so a strategy that needs NIFTY's spot and ten strikes reads megabytes, not the day. That is [the replay store plan](../../next/replay-store-plan.md), and the choice between it and the raw cache is the operator's ([questions.md](../../questions.md), row 9).

## 5. Neighbours and ports

Running on the box at the time: `cbl-*` (broker login, `127.0.0.1:47440`), `market-data-dwndr-*` (`127.0.0.1:3789`, `127.0.0.1:9000`), `boe-*` (`47410`–`47413`, `47421`–`47423`, `47430`–`47434`), `portview`. **`47450` was free** and is the port proposed for this stack. `cloudflared` was active.

`/srv/backup/RUST_MRKT_DATA/compressed/` holds seven older files from `algo_engine` (`2026-03-19_live.bin.zst` to `2026-04-22_live.bin.zst`, 138–242 MB, readable by `beonedge`), in that engine's own format, which tickvault's docs say its files are not compatible with. Whether to read them is [row 14](../../questions.md).

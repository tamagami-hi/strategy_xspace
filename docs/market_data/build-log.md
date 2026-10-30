# The market data library: build log

What was built in the library, newest last. The platform's own build log is [plans/build-log.md](../plans/build-log.md).

The `ssp-feed` skeleton came with the platform's A0 and is recorded in [its build log](../plans/build-log.md). The library's own milestones start with A1, the archive reader.

## A1. The archive reader, index chains, 2026-10-30

**Asked by the operator:** Stage A of the build order, A0 to A7 in order. A1 is built in commits `82d13f0` to `be9a3a6`, and its evidence is `3b7a4c8` ([report](reports/2026-10-30/a1-decode.md)).

- **Built:**
  - **The fixtures** (`82d13f0`): `tests/fixtures/generate.py` writes them with tickvault's own codec at `5f62a2f`. Schema-2 days go through its `IndexBinWriter`, one cycle per capture generation. Schema 1 goes through a port of its test builder `_write_v1_file`. Frames its writer would refuse go through `encode_index_frame` without `validate()`, checked byte-equal to the real encoder on a valid frame. Every file is compressed by its `compress_file`. The ports are in `fixture_codec.py`, the days in `archive_days.py` and the broken copies in `broken_cases.py`. They give a mini archive of 6 files over 5 days (`tests/fixtures/archive/`), 21 broken files in 20 cases (`tests/fixtures/broken/<case>/`), and `manifest.json`, which holds each frame's verdict annotated by hand, tickvault's `scan_frames` counts and what its reader returned.
  - **`ssp-core::archive`** (`8b6c31b` to `24d0a92`):
    - `layout`: the six underlyings and the day files with their segments by number;
    - `source`: streaming zstd;
    - `framing`: records over any `Read`, with torn tails;
    - `wire`: a bounds-checked cursor;
    - `chain::header`, `chain::columns` and `chain::frame`: both schemas, the refusals in their order, and `ChainFrame`, a zero-copy view with 0 read as unknown for prices;
    - `order`: the one timestamp rule;
    - `chain::scan`: the streaming segment and day scans;
    - `chain::day`: `ChainDay`, a day in memory with lookups by second;
    - `check`: the report;
    - `error`: the refusal kinds.
  - **`ssp-app check decode --archive <dir> [--underlying X] [--from D] [--to D]`** (`be9a3a6`): JSON on stdout, one summary line on stderr, exit 0, 1 or 2 ([architecture](../plans/next/architecture.md) §2).
- **Verified** on `falcon` (22 cores, 15 GiB, about 4 GiB free; Rust 1.98.1, uv 0.10.11, Docker 28.5.2), with `ssp-test-postgres` for the integration tests:
  - **The RULES.md sweep** passes, every line, after each of the five code commits. `cargo test --locked` runs 131 tests: `ssp-core` 80, `ssp-app` 19 unit and 23 integration, `ssp-feed` 6 and 3. pytest runs 7 and Vitest 7.
  - **Coverage:** `cargo llvm-cov --workspace --locked --ignore-filename-regex '/tests/' --summary-only --fail-under-lines 80` gives 98.62% of 1,377 lines, 96.37% of regions and 98.17% of functions. The archive's files are each at 98.9% of lines or more, except `error.rs` at 93.3%. `pytest --cov=ssp_worker` is unchanged at 85.29%.
  - **The fixtures against the reader:**
    - all 26 readable files stream to the manifest's raw sizes and record counts;
    - of the 187 records after the headers of the 21 files with a readable header, 170 are valid and 17 refused with the kind annotated, and all 40,260 values of the valid frames match the value scheme;
    - 18 of the 25 days open with exactly the 156 kept frames, duplicates and refusals annotated, and 7 are refused with the named error;
    - all 27 files match `scan_frames` on frame count, first and last timestamps and truncation, except the cut one, which fails as a read error;
    - the streaming and in-memory paths agree on every count.
  - **Guards:** 41 were undone in turn, and each one's test failed: 5 in framing and layout, 21 in headers and frames, 8 in the merge and the day, and 7 in the runner. The first `short_payload` mutation survived, because the vector count is checked before the bytes are taken; a lenient `vector()` was tried instead, and it failed.
  - **The generator is deterministic:** two runs gave identical sha256 for all 27 `.zst` files and the manifest. Through the runs, tickvault's `git status` stayed empty and its `__pycache__` mtimes did not change. The fixtures are 253,930 bytes in 33 files.
  - **`cargo audit`:** no advisory in 230 crates. zstd 0.14.3, zstd-safe 8.2.0 and zstd-sys 2.1.2 (libzstd 1.5.7) are the new ones.
  - **Over the fixtures in release mode**, the check gives 6 files, 5 days, 37 frames kept, 4 duplicates and 6 refused, with NIFTY 2026-08-27 and 2026-08-31 untrusted, and exits 0.
- **The evidence on `beonedge`** (2026-10-30, 05:55 to 06:08 IST, tickvault idle; [the report](reports/2026-10-30/a1-decode.md) holds the commands, the images and every day):
  - **Every file decodes.** 386 files make 384 days, and no file or day is refused whole. 8,315,075 frames are kept, with 0 duplicates and 0 torn tails. 414,117 frames are refused, every one `header_axis_mismatch`, on 26 schema-1 days.
  - **It matches tickvault:** 386 of 386 files agree with `scan_frames` on frame count, first and last timestamps, truncation and raw size.
  - **The decode rate:** 214.8 GB raw in 66.0 s wall on 1.5 cores, 3,323 MB/s. Days run from 1,471 to 9,324 MB/s (median 3,184). The scan took 174.9 s.
  - **`axis_untrusted`:** 144 days are schema 1, each underlying's first day through 2026-08-31: BANKEX and MIDCPNIFTY 16 each, BANKNIFTY, FINNIFTY, NIFTY and SENSEX 28 each. All 240 days from 2026-09-01 are schema 2.
  - **It reproduces tickvault's own measurement:** over NIFTY's sessions from 2026-08-11 to 2026-08-28, the refusals fall on the same 8 days and number the same 128,110 frames.
- **Decided** (build choices; the A1 plan's §1, as built):
  - **The generator** runs in a throwaway uv environment pinned to tickvault's own numpy 2.5.1 and zstandard 0.25.0. It never runs in tickvault's venv, it sets `sys.dont_write_bytecode`, and it refuses to run while tickvault's codec has local changes.
  - **The fixtures:** each broken case has a root of its own, because the reader checks a file's header against its path. Only `.bin.zst` files are committed, under the `.gitignore` negation `!tests/fixtures/**/*.bin.zst`. The broken days have 5 strikes to keep them small.
  - **Streaming first:** the segment scan keeps only a 40-byte entry per valid frame. `ChainDay` holds a day's decompressed bytes, about 585 MB for a NIFTY day, until the store (B2).
  - **The framer** fills its buffers with its own loop and never uses `read_exact`: a clean end of stream part-way through a record is a torn tail, and any read error stays an error.
  - **What is refused**, and in what order: [the reference](reference/tickvault-archive.md), "What this project's reader refuses". The checks go beyond build-order's two, as rule 5's conservative reading.
  - **The one timestamp rule, made exact** (the reference, "Order, duplicates and torn records"): refused frames are not frames; segments go base first, then by number; at an equal millisecond the later frame wins.
  - **A price of 0 is unknown at the reader;** quantities keep their exact value.
  - **Per-file counts follow `scan_frames`,** so the evidence compares like with like.
  - **`axis_untrusted` marks a day with any schema-1 segment, all of it,** and travels with the day. Nothing is left out in A1; A3 and A4 leave these days out of runs.
  - **`sequence` is counted, never used to order:** `sequence_resets` counts, among the valid frames in file order, those whose sequence does not rise.
  - **A file refused at its header is still walked to its end,** so its framing counts can be compared with `scan_frames`. It contributes no frames, and a read error replaces any earlier refusal, so partial counts are always marked `read`.
  - **`check decode`'s flags are parsed by hand.** It has four flags and the toolchain names no CLI crate (rule 13). A repeated flag is a usage error. An error is `{"kind", "detail"}`. Beyond the plan's two `ignored` reasons, `unknown_underlying` covers a folder under `INDICES/` that is none of the six.
  - **The evidence** used two throwaway images. `ssp-app:a1-be9a3a6` ran as `ssp-check-a1` with ssp-app's planned 1.5 cores and 1280 MB. `ssp-tvscan:5f62a2f` carried tickvault's `bin_codec`, exported by `git archive`, and ran as `ssp-tvscan-a1`, never tickvault's own image (rule 8).
- **Corrected** (rule 20):
  - **The reference** ([tickvault-archive](reference/tickvault-archive.md)): the refusals and their order; the ordering rule made exact and the per-file counts; how the fixtures are made; and the facts of schema 1 below.
  - **The schema change day had no schema-2 segment.** The plan, the reference and row 28 took `INDICES/NIFTY/2026-08-31.p2.bin.zst` and FINNIFTY's for schema-2 segments of a mixed day. They are schema 1, rolled at a width change near 12:00 IST. tickvault's schema 2 arrived in its commit `f30d2bd` at 18:47 IST that evening, so no day in the archive mixes the schemas.
  - **2026-08-31's damage to NIFTY (99.95%) and FINNIFTY (52%) is width damage, and the reader refuses it.** The reference and row 28 had grouped it with the undetectable same-width slides; BANKNIFTY's is the slide tickvault measured.
  - **The other pages:** the feed plan §5 ("refuses the same frame", not "the same file"); architecture §2's runner as built; build-order's status and its `backend/tests/test_index_frame_axis.py` path; SRC-1, SRC-2 (whose "M1" was a stale milestone name) and SRC-4's statuses; README's status, layout and Getting started.
  - **The plan's estimate of "well under 200 KB" for the fixtures** was low. Every value of the value scheme is distinct, so the files compress 4 to 6 times, not the archive's 14 to 27; the fixtures are 253,930 bytes.
- **Not done:**
  - CI on GitHub runs when the operator pushes.
  - The registry and the calendar are A2. The clock that opens `ChainDay` is A3, the matrices B1 and today's live files B10.
  - The generator's files come out mode 0600 on the machine that runs it, because `compress_file` writes through a `NamedTemporaryFile`. A container running as uid 10001 cannot read them until `chmod -R a+rX`; a git checkout is 0644.
  - No question row was added: the evidence found no refused file or day, no `off_date` frame, no refused schema-1 header axis and no disagreeing segments. The next row is still 29.

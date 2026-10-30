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
  - **Guards:** each guard was undone in turn, the tests run, and the guard restored. The review pass (A1a) did it again for every guard at `cb2443e`: each of the 41 fails at least one test, and 53 tests fail under one guard or more. Below, each guard names the test that states it and, in brackets, how many tests failed. The unit tests are in `tests/unit/core/archive/`, the runner's in `tests/unit/app/cli.rs` and `tests/integration/app/check.rs`.
    - **Framing and layout (5):**
      - a torn payload padded to its declared length: `a_payload_shorter_than_its_length_is_a_torn_tail_never_padded` (10);
      - a torn payload refused as a read error: the same test (14);
      - `UnexpectedEof` read as the end of the stream: `a_read_that_fails_mid_payload_is_a_read_failure_not_a_torn_tail` and `a_zstd_stream_cut_short_is_a_read_failure_never_a_torn_tail` (8);
      - a dotfile in a day folder not set apart: `the_dotfile_is_listed_as_ignored_and_never_becomes_a_segment`, and the report's `the_dotfile_is_listed_as_ignored` (3);
      - segments sorted by name: `segments_sort_by_number_so_p10_follows_p2` (1).
    - **Headers and frames (20):**
      - `short_payload`, through a lenient `vector()` that takes the bytes there are: `the_checks_run_in_their_order_and_name_the_first_fault` (7);
      - `vector_length_mismatch` (10), `trailing_bytes` (8) and `off_date` (8): `each_broken_case_refuses_exactly_its_fourth_record`;
      - `axis_empty` (11), `axis_too_wide` (9), `axis_not_positive` (9) and `axis_not_ascending` (11): `each_broken_case_refuses_exactly_its_fourth_record` and `a_schema_1_axis_is_checked_as_a_frame_axis_is`;
      - `header_axis_mismatch`, the v1 length check: `a_schema_1_frame_takes_the_header_axis_and_one_of_another_width_is_refused` (13);
      - `unknown_tag` (8) and `unexpected_header` (6), each record read as a frame instead: `a_record_is_first_judged_by_its_tag`;
      - the vector count's overflow check, by a wrapping multiplication: `a_vector_count_beyond_the_bytes_left_is_short_before_anything_is_read` (1);
      - `no_header` (3), `unknown_schema` (6), `bad_header_axis` (5), and `header_mismatch` for the trading date (5) and for the underlying (4): `the_refused_headers_are_refused_at_file_level`;
      - `bad_header` for trailing bytes (1) and for a date that does not parse (1): `a_malformed_header_is_bad_never_guessed`;
      - a price of 0 read as a price: `a_price_of_zero_is_unknown_and_a_quantity_of_zero_is_zero` (3).
    - **The merge and the day (10):**
      - a second's first frame kept instead of its last: `the_last_frame_of_a_second_is_kept` (6);
      - frames sorted by (timestamp, sequence): `a_sequence_reset_never_reorders` (3);
      - the segments merged in reverse: `every_day_keeps_exactly_the_frames_the_manifest_names`, at 2026-08-31's tie (1);
      - refused frames merged: `a_refused_frame_never_displaces_a_valid_one_in_its_second` (8);
      - only the days whose every segment is schema 1 marked untrusted: `a_day_is_untrusted_whole_when_any_segment_is_schema_1` and `only_the_days_with_a_schema_1_segment_are_untrusted` (8);
      - the segments' header agreement check dropped: `segments_whose_headers_disagree_refuse_the_day` (5);
      - every record of 12 bytes or more counted as a data frame: `every_file_counts_as_tickvaults_scan_counts_it` (5);
      - a file refused part-way keeping its frames in its scan: `a_file_that_fails_part_way_keeps_none_of_its_frames` (1, since `cb2443e`);
      - a refused day's frames merged anyway: `a_refused_file_and_a_refused_day_make_the_report_incomplete` (2);
      - a read error keeping an earlier refusal: `a_read_failure_replaces_an_earlier_refusal` (1, since `cb2443e`).
    - **The runner (6):**
      - an unknown command served: `each_usage_error_is_refused_with_its_reason` (1);
      - exit 0 on a refused day: `a_file_or_a_day_refused_whole_exits_1_naming_the_refusal` (2);
      - exit 0 without `INDICES/`: `a_folder_without_indices_exits_1_with_an_empty_report` (2);
      - an unknown underlying read as no filter: `usage_errors_exit_2_and_print_no_report` (1);
      - `--from` (2) and `--to` (2) each made exclusive: `the_filters_choose_the_underlying_and_the_inclusive_dates` and `one_underlying_and_one_day_give_one_day`.
    - In the first pass, the first `short_payload` mutation survived, because the vector count is checked before the bytes are taken; a lenient `vector()` was tried instead, and it failed.
  - **The generator is deterministic:** two runs gave identical sha256 for all 27 `.zst` files and the manifest. Through the runs, tickvault's `git status` stayed empty and its `__pycache__` mtimes did not change. The fixtures are 253,930 bytes in 33 files.
  - **`cargo audit`:** no advisory in 230 crates. zstd 0.14.3, zstd-safe 8.2.0 and zstd-sys 2.1.2 (libzstd 1.5.7) are the new ones.
  - **Over the fixtures in release mode**, the check gives 6 files, 5 days, 37 frames kept, 4 duplicates and 6 refused, with NIFTY 2026-08-27 and 2026-08-31 untrusted, and exits 0.
- **The evidence on `beonedge`** (2026-10-30, 05:55 to 06:08 IST; [the report](reports/2026-10-30/a1-decode.md) has every day, the images' builds and the scan's script):
  - **The machine:** `beonedge`, x86_64, 8 cores and 14 GiB of memory, 10 GiB of it available (`uname -m`, `nproc` and `free -g` over ssh).
  - **tickvault was idle** at all four checks that Friday morning, before the session: 05:55, 05:58, 06:03 and 06:05 IST (`TZ=Asia/Kolkata date`). Each found 0 raw `*.bin` files written in the previous 5 minutes under tickvault's live `MARKET_DATA/INDICES`, `INDICES_FnO` and `STOCKS` (`find` with `-mmin -5`, read-only over `ssh -o BatchMode=yes beonedge`), and `INDICES/NIFTY/` ended at `2026-10-29.bin.zst`.
  - **The images** were built on `falcon`: `ssp-app:a1-be9a3a6` from `docker/app.Dockerfile`, and `ssp-tvscan:5f62a2f`, which carries tickvault's `bin_codec` exported by `git archive 5f62a2f`. Each was loaded with `docker save <image> | ssh -o BatchMode=yes beonedge docker load`, in 295 s for the two.
  - **The decode** ran from `falcon` as `ssh -o BatchMode=yes beonedge "<command>"`, timed with `date +%s.%N` around the ssh. The command:
    ```bash
    docker run --rm --pull never --name ssp-check-a1 --user 10001:10001 --network none --read-only --tmpfs /tmp --cap-drop ALL --security-opt no-new-privileges:true --cpus 1.5 --memory 1280m -v /srv/data/DATA_DOWNLOADER/ARCHIVE:/data/archive:ro ssp-app:a1-be9a3a6 check decode --archive /data/archive
    ```
  - **The scan** ran the same way, with four differences: `--name ssp-tvscan-a1`; an added `--tmpfs /scratch:rw,size=1200m,mode=1777`; `--cpus 1 --memory 2g`; and `ssp-tvscan:5f62a2f /data/archive` as the image and its argument.
  - **Every file decodes.** 386 files make 384 days, and no file or day is refused whole. 8,315,075 frames are kept, with 0 duplicates and 0 torn tails. 414,117 frames are refused, every one `header_axis_mismatch`, on 26 schema-1 days.
  - **It matches tickvault:** 386 of 386 files agree with `scan_frames` on frame count, first and last timestamps, truncation and raw size.
  - **The decode rate:** 214.8 GB raw at 3,323 MB/s over 64.6 s of decode time (66.0 s wall with ssh), under the 1.5-core cap. Days run from 1,471 to 9,324 MB/s (median 3,184). The scan took 174.9 s wall.
  - **`axis_untrusted`:** 144 days are schema 1, each underlying's first day through 2026-08-31: BANKEX and MIDCPNIFTY 16 each, BANKNIFTY, FINNIFTY, NIFTY and SENSEX 28 each. All 240 days from 2026-09-01 are schema 2.
  - **It reproduces tickvault's own measurement:** over NIFTY's sessions from 2026-08-11 to 2026-08-28, the refusals fall on the same 8 days and number the same 128,110 frames.
  - **Cleanup:** `docker image rm ssp-app:a1-be9a3a6 ssp-tvscan:5f62a2f` on `beonedge` and on `falcon` removed both images from both machines. Afterwards, on `beonedge`, `docker ps -a --filter name=ssp-check-a1 --filter name=ssp-tvscan-a1` and `docker image ls --filter 'reference=ssp-*'` printed nothing, and `ssp-placeholder` was untouched (up 14 hours).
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

## A1a. The review's corrections, 2026-10-30

**Asked by A1's review** (pass 1, `CHANGES_REQUESTED`): two findings in this log's A1 section. The section left the `beonedge` command, the machine, the idle checks and the cleanup to the report, which is not in RULES.md's authority order, and it put 66.0 s of wall time beside a rate measured over 64.6 s of decode time (medium). It also counted the guards undone without naming them, so rule 12's evidence for decoding the archive was only in the build's own notes, outside git (low). A milestone is done when its build log holds its evidence and the command that produced it (build-order, "How to use this"), so the review asked for both in the A1 section's own bullets. That section was completed in place, and this one says what changed. Fixed in `cb2443e`, which adds two tests, and in the documents with this section. No source changed.

- **Corrected:**
  - **The evidence on `beonedge`** in A1 now has the machine, the four idle checks, how the images were loaded, the decode's `docker run` line, the scan's other flags and the cleanup. Its rate is 3,323 MB/s over 64.6 s of decode time; 66.0 s is the wall time with ssh.
  - **The guards** in A1 are named, each with the test that states it. A1 first said 41 (5, 21, 8 and 7), from the first pass's notes. Those name 20 guards under headers and frames, and they list the dotfile guard under both the layout and the runner. It is one arm of `list_underlying` in `layout.rs`; undone once, it fails the layout's test, the report's and the binary's. The notes' "keeping a refused file's frames" can mean the file's own scan or the day's merge, so both were undone. So was the rule that a read error replaces an earlier refusal, which A1's "Decided" records. That gives 5, 20, 10 and 6.
  - **Two guards had no failing test** at `b5efbe3`. With the first undone, `scan_stream` no longer cleared a file refused part-way, so its segment reported the frames read before the error as valid. The second is a read error replacing an earlier refusal. The fixtures' one read error, `zstd_truncated`, yields 0 records before zstd's "incomplete frame", so no fixture could show either. `cb2443e` adds a test for each, feeding a fixture's own raw bytes and then a read error to `scan_stream`. With the clear undone, NIFTY 2026-09-01 followed by a read error reports 16 valid frames and 2 sequence resets, where the test wants 0 and 0. With the replacement undone, the `unknown_schema` file followed by a read error keeps `unknown_schema`, where the test wants `read`.
- **Verified** on `falcon` (22 cores, 15 GiB, about 5 GiB free; Rust 1.98.1, uv 0.10.11, Node 24.21.0, Docker 28.5.2), with `ssp-test-postgres` (postgres:17-alpine) on 127.0.0.1:54329:
  - **The guards:** all 41 were undone one at a time in a `git archive` copy of `cb2443e` (equal to the commit by `diff -r`), built into its own target directory. Each run took 3.9 to 5.1 s (174 s in all) for `ssp-core`'s tests, `ssp-app`'s unit tests and its `check::` tests, and the guard was restored after it. Every guard failed at least one test. The checkout was never edited.
  - **The RULES.md sweep** passes, every line. `cargo test --locked` runs 133 tests: `ssp-core` 82, `ssp-app` 19 unit and 23 integration, `ssp-feed` 6 and 3. pytest runs 7, and Vitest 7 in 3 files; the dashboard builds to 328.83 kB of JS (104.93 kB gzip). `bash -n` passes on 17 scripts, `status.sh --do validate` passes, and both env examples hold the same 34 keys.
  - **Coverage** is unchanged, since no source changed. `cargo llvm-cov --workspace --locked --ignore-filename-regex '/tests/' --summary-only --fail-under-lines 80` gives 98.62% of 1,377 lines, 96.37% of regions and 98.17% of functions. `pytest --cov=ssp_worker` gives 85.29% of 34 statements, and `npm run coverage` 100% of 31 lines and 94.73% of 19 branches.
  - **Nothing ran on `beonedge`:** the findings needed no new evidence, and the market was open (PRJ-6). No `ssp-*` image or container is left on `falcon`.
  - The relative links in the two touched documents resolve.
  - **A1's "CI on GitHub runs when the operator pushes":** it has run. The operator pushed `b5efbe3` and `cb2443e`, and runs 41000229894 and 41000722187 passed all eight jobs (`gh run view`). On `cb2443e`, CI's Rust job ran the same 133 tests, `cargo audit` scanned 230 crates, and CI's coverage total equals the local one, 98.62% of 1,377 lines.
- **Not done:**
  - The review's two notes, which it did not count as findings: `FrameRefusal::ALL` has no reader, and `FrameRef.sequence` is read only by tests (rules 13 and 15). Both are source changes, left for the next change to `archive/`.
  - No question row was added; the next is 29.

## A2. The registry and the calendar, for index chains, 2026-10-30

**Asked by the operator** (2026-10-30, 09:5x IST): A2 of the build order, narrowed to the index chains. Before the first key, the operator asked for two follow-ups to A1 and seven settled questions: the keys' spelling, the key record's parts and the first and last day seen, crc32c in the toolchain, which frames contribute keys, a bad CRC that is not a torn tail, which exchange's session decides "open now", and the runner. The operator also asked for a golden `registry.v1.log` with four tests and for the evidence on `beonedge`. A2 is built in ten commits, `d668e72` to `321ec32` (tasks 1 to 10), and this section is the eleventh (`d2af1ff`). The integration pass then added four tests (`4b638bb`, `913bbd3`). It made two of them fail on an assertion rather than an `unwrap` (`d343946`), and it corrected this section.

- **Built:**
  - **The follow-ups** (`d668e72`, `2a6b571`): `check decode --underlying FOO` now says FOO is not one of the six underlyings and names them. `archive::chain::axes` streams a day's strike axes through the scan's new `scan_stream_with` and `scan_segment_with` visitors. It keeps one axis per change and a 4-byte index per valid frame, so registration never opens `ChainDay` (about 585 MB for a NIFTY day).
  - **The plans, before any key** (`70e82de`, `cdedce5`): [security-id-plan](next/security-id-plan.md) §2 spells every key and §3 gives the bytes (row 29). Architecture, data-model, the engine's plans, build-order and build-prompts gain crc32c, the runner and the either-exchange hold (the platform's row 30).
  - **`ssp-core::registry`** (`175569c` to `5c88221`):
    - `key`: canonical keys, spelled from their parts;
    - `bytes` and `record`: the 16-byte header and CRC-32C records of kinds 1 to 3;
    - `log`, `table` and `writer`: the append-only `registry.v1.log` and its `registry.lock` (std's `File::try_lock`). A torn tail goes with its unfinished batch, and a bad record anywhere refuses the file without touching it;
    - `register`: `register_index_chains`, archive order, one write and fsync per date;
    - `rebuild`: the rebuild check;
    - `summary`: the ids per underlying and kind.
  - **`ssp-app check register --archive <dir> --registry <dir>`** (`c0e9986`): the JSON report of [architecture](../plans/next/architecture.md) §2, with `peak_rss_kib` from `VmHWM`; exit 0, 1 or 2.
  - **The golden registry** (`0a75743`): `tests/fixtures/registry/registry.v1.log`, 28,516 bytes in 250 records, tracked under the `.gitignore` negation `!tests/fixtures/registry/registry.v1.log`, with the operator's four tests.
  - **`ssp-core::calendar`** (`321ec32`): `archive::chain::scan::scan_header` reads a segment's first record only. `calendar::days` gives each index day's expiry, its DTE in calendar days (the engine's ENG-9), its axis trust (row 28) and the trading dates. `calendar::market` takes `market_sessions` and `exchange_holidays` rows as plain data and answers whether work is held at an instant (the platform's PRJ-6, row 30).
- **Verified** on `falcon` (22 cores, 15 GiB; Rust 1.98.1, cargo-llvm-cov 0.9.1, cargo-audit 0.22.2, uv 0.10.11, Node 24.21.0, Docker 28.5.2), with `ssp-test-postgres` (postgres:17-alpine) on 127.0.0.1:54329:
  - **The RULES.md sweep** passes, every line, before each of the eleven commits, and before the integration pass's `913bbd3` and its last commit. `cargo test --locked` runs 265 tests: `ssp-core` 197, `ssp-app` 26 unit and 33 integration, `ssp-feed` 6 and 3 (A1a ended at 133, and `d2af1ff` at 261). pytest runs 7, and Vitest 7 in 3 files; the dashboard builds to 328.83 kB of JS. `bash -n` passes on 17 scripts, `status.sh --do validate` passes, and both env examples hold the same 34 keys.
  - **Coverage:** `cargo llvm-cov --workspace --locked --ignore-filename-regex '/tests/' --summary-only --fail-under-lines 80` gives 97.80% of 2,862 lines, 95.37% of 4,512 regions and 96.31% of 406 functions (97.17%, 94.57% and 95.57% at `d2af1ff`). `calendar/days.rs`, `calendar/market.rs`, `axes.rs`, `key.rs`, `bytes.rs`, `record.rs`, `log.rs` and `table.rs` are at 100% of lines. `rebuild.rs` is at 97.58%. Two of its gaps cannot happen: replaying a batch the reader has already accepted, and a date or source that differs, since the re-derivation takes both from the logged record. The third is an archive listing that fails. Of the files A2 added, the lowest are:
    - `registry/error.rs` (61.54%): the `kind()` names of 7 of `BadRecord`'s 14 variants and 3 of `RegistryError`'s 6, which no test reads;
    - `registry/writer.rs` (88.52%): a failed write, fsync or lock, which no test can cause;
    - `ssp-app`'s `register.rs` (93.99%): a failed registration, log read or report write, and one argument of the summary line, marked unrun although a test checks that line.
  - **Tests first:** every task's tests failed before its code: 99 compile errors for the calendar's 28 tests, 122, 55, 21 and 13 for tasks 5 to 8, 7 of 7 integration tests for the runner, and 4 of 4 golden tests before the file existed. The integration pass's four tests cover checks the code already made, so they passed when written. Each of its twelve guards below, undone by hand, makes one of them fail on its assertion, and each passed every test at `d2af1ff`.
  - **Over the fixtures** (`cargo run --release -q -p ssp-app -- check register --archive tests/fixtures/archive --registry "$(mktemp -d)"`): exit 0. It registers 5 source-days on 4 dates and 245 keys, the number derived from `manifest.json` alone. `IDX:NSE:NIFTY` is 1, `IDX:NSE:INDIAVIX` 2, `IDX:NSE:BANKNIFTY` 27 and `OPT:NFO:NIFTY:2026-11-03:2420000:CE` 72. The groups are NIFTY options 228 (ids 3 to 245), BANKNIFTY options 14 (28 to 41), and one id each for NIFTY's spot, BANKNIFTY's spot and India VIX. The log is 28,516 bytes, equal to the golden file after byte 16, and the rebuild check reproduced it over 5 source-days and 245 keys. Registration took 0.9 ms, the rebuild 0.5 to 0.8 ms, and `peak_rss_kib` was 5,892 to 7,756 over three runs.
  - **The calendar over the fixtures:** NIFTY 2026-08-27, 08-31, 09-01 and 10-29 and BANKNIFTY 09-01 have DTE 5, 1, 0, 5 and 28. Only 2026-08-27 and 2026-08-31 are `axis_untrusted`. Every day's expiry equals the manifest's, the broken roots' refused headers included. The market tests type data-model §2's nine seeded rows and check the open (09:15:00), the exclusive close (15:40:00), the 2026-08-03 and 2026-12-07 rows, a weekend, a holiday listed for both exchanges and for NSE alone, unknown sessions and the IST zone.
  - **`cargo audit`:** no advisory in 233 crates (1,386 advisories). crc32c 0.6.8, rustc_version 0.4.1 and semver 1.0.28 are the new ones.
  - **A1's fixtures are unchanged:** `git diff 6de571e -- tests/fixtures/archive tests/fixtures/broken tests/fixtures/manifest.json` is empty. `grep -rn ChainDay crates/ssp-core/src/registry` finds nothing.
  - **The integration pass** (2026-10-30, after the eleven commits):
    - Every A2 commit that changed code passed fmt, clippy and `cargo test --locked` alone. The eight before the pass, `4b638bb` and `913bbd3` were checked in `git archive` copies (136, 141, 171, 199, 216, 229, 233, 261, 264 and 265 tests). `d343946` was checked in the checkout just before its commit (265).
    - The release runner over the fixtures again gave 245 ids and a log equal to the golden after byte 16, with `peak_rss_kib` 5,964.
    - It was also run over each of the 20 `tests/fixtures/broken` roots. It refused exactly the 7 days A1 refuses whole, with exit 1 and no batch. It registered each of the other 13 as 12 keys in 1,455 bytes, and the rebuild reproduced each log.
    - The golden file's five day records equal `check decode`'s days over the same archive, field for field: the expiry, the kept, duplicate and refused frames, the axis trust, and each segment's name, schema version, valid frames and rate.
    - CI passed all 8 jobs on the operator's two pushes; the integration pass pushes nothing. Run 41026027215 on `d2af1ff` (pushed 13:52 IST) had 261 tests and 97.17% of lines. Run 41033851839 on `ee32199` (14:59 IST), which holds `4b638bb` and `913bbd3`, had 265 tests and 97.80% of lines. `cargo audit` scanned 233 crates in each.
    - The 23 Markdown files A2's commits touched hold 443 relative links, none broken. They held 451 at `d2af1ff`, before the operator's rule commits edited three of them.
  - **Guards:** each was undone in turn, the tests run, and the guard restored. Each names the test that states it and, in brackets, how many tests failed. The unit tests are in `tests/unit/core/` and `tests/unit/app/`, the runner's in `tests/integration/app/`.
    - **The follow-ups (4):**
      - the old folder message for an unknown name: `an_underlying_that_is_none_of_the_six_is_refused_naming_them` and `an_unknown_underlying_names_the_six_and_not_a_folder` (1 and 1);
      - every frame's axis stored: `only_an_axis_that_differs_from_the_last_is_stored` (2);
      - the axes kept when a file fails part-way: `a_file_that_fails_part_way_keeps_no_axes` (1);
      - the valid entries in file order instead of the kept frames: `every_kept_frames_axis_is_the_one_chain_day_and_the_manifest_give` (1).
    - **The record bytes (4):**
      - the CRC over the payload without the kind: the hand-typed records and every framed read (10);
      - no spelling check in a key record: `a_key_record_whose_parts_spell_another_key_is_refused` (1);
      - `IDX` keys accepted on `NFO`: `an_index_key_on_the_wrong_exchange_is_refused` (2);
      - a strict trailing-bytes check: `bytes_after_the_known_fields_are_ignored` (1).
    - **The log and the writer (5):**
      - truncating at the torn record: `a_torn_tail_goes_with_its_unfinished_batch_and_nothing_else` (2);
      - a bad CRC truncated as torn: `a_bad_record_anywhere_refuses_the_registry_and_leaves_the_file_unchanged` (1);
      - a bad record skipped: `a_bad_record_in_the_middle_stops_the_reader_there` (3);
      - no density check: `ids_run_one_two_three_with_no_gap_or_repeat` (3);
      - no `try_lock`: `a_second_writer_finds_the_registry_locked_until_the_first_is_dropped` (1).
      - Updating the table before the fsync is not testable, since nothing makes a write or an fsync fail on demand (said in `0535dbd`).
    - **Registration (7):**
      - frames in file order: `the_merge_s_order_not_the_files_assigns_the_ids` (1, a test added because no plain fixture shows it);
      - PE before CE (5) and the spot after VIX (5): the manifest comparisons;
      - known keys not skipped (12);
      - a day refused whole registered: `a_day_refused_whole_is_reported_and_gets_no_batch` (1);
      - the rebuild ignoring the day record: `a_batch_the_archive_does_not_give_is_reported_at_its_day` (1);
      - only new ids in a day record (4).
    - **The runner (3):**
      - exit 0 on a refused day: `a_day_refused_whole_exits_1_and_is_listed` (1);
      - the registry opened before `INDICES/` is checked: `an_archive_without_indices_exits_1_and_creates_no_registry` (1);
      - a missing registry folder created: `a_registry_folder_that_does_not_exist_or_is_not_named_is_a_usage_error` (1).
    - **The golden file (7):**
      - the torn-tail guard: `a_torn_last_record_is_truncated_with_its_batch_and_registered_again` (1);
      - a bad CRC truncated, and one skipped: `a_bad_crc_is_refused_where_it_is_and_the_file_left_unchanged` (1 each);
      - the key id, a day's frames, the stored CRC or a strike in the wrong byte order: `the_golden_log_reads_as_the_manifest_says` (4, 2, 4 and 2 of 4).
    - **The calendar (9):**
      - NSE alone deciding: `a_holiday_listed_for_one_exchange_alone_still_holds_the_other_s_session` (3);
      - an inclusive close: `the_close_is_exclusive` (1);
      - the latest row overall instead of the latest in force: `the_2026_08_03_rows_take_effect_on_their_date` (10);
      - the expiring close ending the session: `the_2026_12_07_rows_close_at_15_45_and_the_expiring_close_ends_nothing` (1);
      - unknown read as closed: `a_session_with_no_row_in_force_is_unknown_and_held` (2);
      - the expiry taken from one segment: `segments_that_disagree_give_no_expiry` (2);
      - DTE in whole weeks (3) and in trading days (3): `dte_counts_calendar_days_to_the_expiry`;
      - `scan_header` without the path check: `scan_header_refuses_a_missing_header_a_wrong_date_and_a_cut_stream` (2).
    - **The integration pass (12, `4b638bb`, `913bbd3` and `d343946`),** each failing on an assertion. Before `d343946`, six of them failed on an `unwrap` of the missing difference instead:
      - the rebuild not comparing the batch's number of new keys, its attributes, or the day record's `expiry_date`, `duplicates`, `refused` or `axis_untrusted`: `every_other_field_of_a_batch_is_compared_with_the_archive` (1 each);
      - a day the archive now refuses taken as the logged one, and a source that is no index chain read as NIFTY's: `a_day_the_archive_now_refuses_or_a_source_that_is_no_index_chain_is_reported` (1 each);
      - a log ending in an unfinished batch passed as reproduced: `a_log_ending_in_an_unfinished_batch_is_not_reproduced_and_says_why` (1);
      - the runner's exit code without the rebuild's result, the difference left out of the report, and the summary line saying reproduced whatever the rebuild found: `a_rebuild_that_differs_exits_1_and_names_the_day` (1 each).
    - **Across the features' seams,** seven guards were undone again at `d2af1ff` in a `git archive` copy, and each failed:
      - the unknown-underlying message: 1 cli and 1 `check::` test;
      - every frame's axis stored (2 axes tests), the axes kept when a file fails part-way (1), and the valid entries in file order (2 axes tests and `the_merge_s_order_not_the_files_assigns_the_ids`);
      - `scan_header` without the path check (2 scan and 2 calendar tests), and the expiry from one segment (2);
      - `headers_disagree` never refusing, the check that A1's day, the registry and the calendar share: 8 `ssp-core` tests, 1 `check::` and 1 `register::`.
- **The evidence on `beonedge`** (2026-10-30, 22:38 to 22:51 IST, after the close; [the report](reports/2026-10-30/a2-register.md) has the poller, the memory samples and every group's first and last key):
  - **The machine:** `beonedge`, x86_64, kernel 7.0.0-38, 8 cores and 14 GiB of memory, 11 GiB of it available (`uname -mr`, `nproc` and `free -g` over ssh), with cgroup v2 and its `memory` controller (`stat -fc %T /sys/fs/cgroup`, `cgroup.controllers`).
  - **tickvault was idle** at all four checks that Friday night: 22:38, 22:47, 22:48 and 22:50 IST (`TZ=Asia/Kolkata date`). Each found 0 raw `*.bin` files written in the previous 5 minutes under tickvault's live `MARKET_DATA/INDICES`, `INDICES_FnO` and `STOCKS` (`find` with `-mmin -5`, read-only over `ssh -o BatchMode=yes beonedge`), and all six `INDICES/<U>/2026-10-30.bin.zst` in the archive, written there between 15:42 and 15:44 IST.
  - **The image** `ssp-app:a2-d2af1ff` was built on `falcon` from `docker/app.Dockerfile` in a detached worktree of `d2af1ff`, in 149.1 s from a cold cache (95.6 MB). It was loaded with `docker save ssp-app:a2-d2af1ff | ssh -o BatchMode=yes beonedge docker load` in 88.7 s. Over the fixtures on `falcon` it gave the report that `cargo run --release` gives at that commit, once the paths, the times and `peak_rss_kib` were deleted, and a 28,516-byte log, the golden file's size.
  - **The run** went from `falcon` as `ssh -o BatchMode=yes beonedge "<command>"`, timed with `date +%s.%N` around the ssh, under the tracks' `beonedge` lock (`flock`) from the load to the removal. The command:
    ```bash
    docker run --rm --pull never --name ssp-check-a2 --user 10001:10001 --network none --read-only --tmpfs /tmp --tmpfs /registry:rw,size=64m,mode=1777 --cap-drop ALL --security-opt no-new-privileges:true --cpus 1.5 --memory 1280m -v /srv/data/DATA_DOWNLOADER/ARCHIVE:/data/archive:ro ssp-app:a2-d2af1ff check register --archive /data/archive --registry /registry
    ```
  - **Every archived index chain day registers:** exit 0, with 390 source-days on 69 dates (A1's 384 on 68 dates through 2026-10-29, and 2026-10-30's six), none refused and none ignored.
  - **The ids per underlying and kind:** 10,863, dense from 1. Options: BANKEX 908, BANKNIFTY 1,176, FINNIFTY 1,162, MIDCPNIFTY 998, NIFTY 3,056 and SENSEX 3,556. The six spots and India VIX have one id each. In archive order `IDX:NSE:BANKNIFTY` is 1, `IDX:NSE:INDIAVIX` 2 and `IDX:NSE:NIFTY` 408. NIFTY's options run from `OPT:NFO:NIFTY:2026-07-28:2140000:CE` (409) to `OPT:NFO:NIFTY:2026-11-03:2520000:PE` (10,405), and the last id, 10,863, is `OPT:BFO:SENSEX:2026-11-05:7920000:PE`.
  - **The registry:** 1,581,892 bytes, with 10,863 key records, 390 day records and no attribute record; nothing was truncated.
  - **The wall time:** 137.6 s with ssh. The report's `wall_ms` is 136,324, of which the registration took 68,156 ms and the rebuild check 68,162 ms. That is 988 ms a date on average, on one thread under the 1.5-core cap, against replay-store-plan §4's target of under 10 s for a day's `registry_check`, which also writes A3's market row.
  - **The container's peak memory:** `memory.peak` was read from the host every 0.5 s while the container lived, the last time 0.53 s before its cgroup went. It was 1,342,177,280 bytes, the 1280 MiB cap, from 15 s into the run. It counts everything charged to the container: the page cache of the archive files read (`file` up to 1266.7 MiB), which the kernel reclaims at the cap; the registry's tmpfs (`shmem` 1.5 MiB); kernel memory (3.6 MiB); and the process's anonymous memory (`anon` up to 17.3 MiB). The process's own peak, `VmHWM`, was 22,516 KiB (22.0 MiB).
  - **The rebuild check reproduced it,** over 390 source-days and 10,863 keys, with no difference.
  - **The code since:** `git log --oneline d2af1ff..main -- 'crates/ssp-core/src/registry/**' 'crates/ssp-core/src/archive/**' 'crates/ssp-app/src/check*'` printed nothing at `63a9f2d`, so the evidence stands for `main`'s registry and archive code.
  - **Cleanup:** `docker image rm ssp-app:a2-d2af1ff` on `beonedge` and on `falcon`. Afterwards, on `beonedge`, `docker ps -a --filter name=ssp-check-` and `docker image ls --filter 'reference=ssp-*'` printed nothing, and `ssp-placeholder` was untouched (up 31 hours).
- **Decided** (the A2 plan's §1 and §2, as built):
  - **The keys** are spelled as security-id-plan §2's examples: the exchange for a spot, India VIX or a stock (`NSE`, `BSE`), the derivatives segment for an option or a future (`NFO`, `BFO`), the header's underlying and expiry verbatim, the strike in paise, `CE` or `PE` (row 29).
  - **First and last day seen are never written per key:** each day record lists the ids its kept frames contribute, and a reader takes the earliest and latest date.
  - **Which frames contribute:** every frame the merge keeps contributes its spot, India VIX, then each strike CE before PE. A refused frame and a duplicate contribute none. A source-day refused whole gets no batch and is reported.
  - **A bad record that is not a torn tail** refuses the registry wherever it is, the last record included; the writer truncates only a torn tail with its unfinished batch. A length outside 1 to 1,048,576 is a bad record as soon as its 4 bytes are there (corrected in §3 in `0535dbd`).
  - **`tickvault_rate` is kept per segment** in the day record and never used (the engine's ENG-8).
  - **The runner** holds the writer, and so the lock, through the rebuild check. With no `INDICES/` it reports `indices_found: false` and exits 1 without opening the registry.
  - **The calendar reads headers only,** through `scan_header`. A day whose header is refused, or whose segments disagree, has no expiry and is `axis_untrusted`, since an axis that cannot be checked is not trusted. `IndexDay` holds A1's `ChainDayFiles` (the underlying, the date and the segments) beside its headers.
  - **The market hours** are a pure function of an instant and the rows. Each exchange's `fo` session in force is the latest row on or before the date. A session is open from its open, inclusive, to its close, exclusive, and `expiring_index_close` does not end it. When either exchange is open the state is `Open` with the latest close among them. When an exchange's trading day has no row in force the state is `Unknown`, and it wins over `Open`, since the day is held to its end.
  - **Six fields that only tests read stay** until the milestone that reads them, and "Not done" names each one's reader. Rule 15 asks that a field arrive with its reader, but A2's tests, most of them the plan's, assert these six (the close in force, the IST date, "not a trading day", a missing `INDICES/`, a new log, the expiring close), and taking the fields out would drop those cases.
- **Corrected** (rule 20):
  - **The market data plan** (`70e82de`, `0535dbd`): security-id-plan §2's keys spelled out and §3's bytes, batches, torn tail, bad records and frame keys; row 29.
  - **The platform's and the engine's plans** (`cdedce5`): architecture §2's toolchain (crc32c) and runner and §3's hold, data-model §2 and §5, analytics-worker §5 and §8, simulator §7 and §11, build-order A2 and A6, build-prompts §1 and §3; row 30.
  - **What A2 built** (`c0e9986` and this section's commit): architecture §2's runner sentence as built, README's Getting started, the manual's "Registering the archive", and the statuses and indexes.
  - **This section** (the integration pass): it counted A2's built commits as eleven, and itself as the twelfth; they are ten, and it is the eleventh. Its coverage note blamed I/O failures for `rebuild.rs`'s untested comparisons, and unprinted messages for `error.rs`'s unread `kind()` names. The review then found that its "Not done" left out four of the six fields that only tests read; they are listed now.
- **Not done:**
  - CI has run up to `ee32199` (above); `d343946` and this section's commit run when the operator pushes them.
  - [code-checks](../code-checks.md) still lists the `beonedge` registration evidence as pending, under `ssp-core::registry`. A docs-only commit never touches that page, so its next rewrite drops the line.
  - Carried from A1a, outside the operator's scope for A2's archive changes: `FrameRefusal::ALL` has no reader, and `FrameRef.sequence` is read only by tests.
  - `SessionRow.expiring_index_close` and `IndexDay::error` are read only by tests until A3 (the expiry instant, ENG-9) and A6 (the hold and its listing) read them.
  - `Opened.created` and the registry errors' `kind()` names are also read only by tests (rule 15). The runner reports `created_unix_ms` and `truncated_bytes`, and prints a refused registry's message without its kind.
  - `MarketHours.date`, `MarketHours.trading_day` and `MarketState::Open`'s `closes` are read only by tests until A6, whose market-hours hold and `GET /api/v1/market/status` report the trading day and the close in force ([http-api](../plans/next/http-api.md) §8). `Registration.indices_found` is read only by tests until A6's `registry_check` job reads it: `ssp-app check register` looks for `INDICES/` itself before it opens the registry, so that it makes no file. With `SessionRow.expiring_index_close` and `Opened.created`, these are the only fields A2 added that no code in `src` reads. Each of its 160 named public fields was renamed where it is built or written and `cargo check --workspace --lib --bins` run, which fails wherever `src` reads the field; its 20 tuple variants are all matched or printed.
  - A3: the per-day market table joins `register_index_chains`, and the clock still opens `ChainDay`. A6: `registry_check` queued at the start and after each close, and `market_sessions` and `exchange_holidays` read from Postgres into `SessionRow` and `HolidayRow`. B3: stocks, index futures and attribute records. B10: `ssp-feed` follows the registry from an offset.
  - No question row was added beyond 29 and 30; the next is 31.

## A2b. The scope's plan for the library, 2026-10-30

**Asked by the operator** (2026-10-30): apply the scope (the platform's PRJ-9) to the plans, documents only. The whole change is in [the platform's build log](../plans/build-log.md) A2b; this section holds the library's choices. Nothing of the library's code changed: at HEAD the six names are `archive::layout::Underlying`, an enum whose `ALL` is the source order, and `registry::key`'s `on_bse` is the only branch on the exchange.

- **Decided** (build choices):
  - **The classifier is compiled into `ssp-core`** (`ssp-core::exchange`, a row per index and one rule for stocks), so `ssp-app check decode`, `check register` and, from A7, `check run`, which have no database, read it as the services do ([architecture](../plans/next/architecture.md) §2). **A row never changes once its underlying's first key is registered** (SID-2, rule 9): a key record carries its exchange, the reader spells each key from the record alone and refuses one whose exchange differs from its classified underlying's row, and the golden registries hold NIFTY's, BANKNIFTY's and (from A3) SENSEX's keys, so a changed row fails their tests. A record of an underlying the release has no row for is read as recorded, so a release reads the keys a later one classified. A new index gets its row in a release once the operator has confirmed its exchange in a question row ([security-id-plan](next/security-id-plan.md) §3).
  - **The underlying is its folder's name, ordered by its bytes:** `Underlying` becomes a `Copy` name of capital letters and digits, 1 to 31 bytes, with no list in the code. Byte order gives today's source order, `BANKEX` to `SENSEX`, so no stored byte moves; a new index takes its name's place (`NIFTYNXT50` between `NIFTY` and `SENSEX`). Before its row exists it is listed and its source-days reported `unclassified`: no key, no day record, no run, its exchange never guessed (rule 5). Once classified, its days register after the existing ids, as an older day added later.
  - **The SENSEX fixture day goes in a root of its own,** `tests/fixtures/sensex/`, since `tests/fixtures/archive/` is A2's golden registry's rebuild and gains no file. Its date, 2026-10-29 (its own expiry, DTE 0), puts its batch last in archive order, so appending it to A2's golden and registering both roots from scratch give the same bytes but the header's time; a spot base of 8,204,500 paise makes ATM 82,000, so `OPT:BFO:SENSEX:2026-10-29:8200000:PE` is id 254. The second golden, `registry.v1.sensex.log`, is written once by appending to a copy of A2's and is never regenerated; its tests check that its first 28,516 bytes are A2's.
- **Corrected** (rule 20, `fc65e2f`, `ca382af`, `ccd9a44`, `609ef7e`): [security-id-plan](next/security-id-plan.md)'s status, §2 (the exchange from the classifier, the SENSEX key's golden home) and §3 (the order by name bytes, unclassified underlyings, reading without the classifier, "The golden registries"); [feed-api-plan](next/feed-api-plan.md)'s status, §1 (the role's four tables), §4 (`GET /api/feed/v1/underlyings`), §7 and §10; [replay-store-plan](next/replay-store-plan.md)'s status and §3 (its reader fills the run's day form; the transcoder streams within the system job's share); [tickvault-archive](reference/tickvault-archive.md)'s fixtures (later days in roots of their own).
- **Not done:** all of it is code to come: the classifier, the names, the SENSEX day, the second golden and the catalogue in A3; the catalogue's futures and stocks in B3; the feed's route in B10. A3 is the `data` track's first milestone ([parallel-build](../plans/next/parallel-build.md)) and waits, like every track, on the platform's row 31. No row was added here; the next is 32.

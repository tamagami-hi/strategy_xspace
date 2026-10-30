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

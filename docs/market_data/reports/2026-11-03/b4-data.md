# B4 DATA: view, clock, matrices, derived bars and warm-up

**DATA's milestone part is complete, 2026-11-03.** Its original review and focused follow-up are approved after D1–D3 and PRODUCT V1; required verification passes. This is not the whole simulator/B4 or Stage B close, and closes no operator gate. The simulator stays in `next/`; ENGINE's fills/runs and PRODUCT's replay sessions remain unfinished. DATA B2/B10 were not started.

## Exact verification

Final code fingerprint: **`58b59d32dc5749cccb8febb27b0c96a6f75115cb`** (`58b59d3`). The focused refresh ran at documentation HEAD `34238a098a527cbcc83f3634f82b54444f3c7206`; `b04a0ad` and `34238a0` changed documentation, not that fingerprint.

- One whole close sweep at `a03496a`: **31 check entries, PASS** (30 executed, one exact-fingerprint locked Rust suite reused).
- PRODUCT `58b59d3` then changed only 11 app source/test paths. **Eight focused refresh entries pass** (seven executed, its locked Rust suite reused). App formatting/clippy/coverage/build and Playwright were refreshed; DATA/core/feed, Python/UI, release and dependency checks were not blindly repeated.
- The combined record therefore has **39 passing entries: 37 executed and two exact-fingerprint locked-suite reuses**, with each command, exit, timestamp, log and SHA-256 in [verification.json](b4-data/verification.json). The [current code-check record](../../../code-checks.md) contains only the final numbers.

| Suite | Passed | Coverage at the final fingerprint |
| --- | --- | --- |
| Rust workspace | **1,073**, 0 failed/ignored: core 699, app unit 126/integration 239, feed unit 6/integration 3 | **97.18% lines**, 21,495/22,119; regions 33,631/35,800 (93.94%); functions 2,760/2,873 (96.07%) |
| Changed `ssp-app` coverage run | 365 (126 unit + 239 integration) | 9,320/9,629 lines (96.79%); source/test hashes of the other crates are unchanged |
| Python | **94**, one combined test/coverage run | **90.72%**, 655/722 statements; unchanged Python/test/migration inputs reused after the app-only change |
| Vitest | **76 in 21 files**, one combined test/coverage run | **98.98% lines**, 683/690; statements 741/748 (99.06%), branches 525/587 (89.43%), functions 343/347 (98.84%) |
| Playwright against the refreshed app | **2**, 0 failed/skipped/flaky | smoke and journey; its own fixture database/data and server |

Rust totals are the sum of the fresh app and unchanged core/feed per-file measurements, not a claim that the whole coverage run was repeated at `58b59d3`. [coverage-rust.json](b4-data/coverage-rust.json), [Python](b4-data/coverage-python.json), [UI](b4-data/coverage-ui.json) and [the refreshed app export](b4-data/refresh-58b59d3/rust-coverage.json) preserve that basis. The [731-path inventory](b4-data/file-inventory.json) records measured sizes, lengths and hashes. DATA's changed Rust source/tests all remain below 400 lines (maximum 348); no source/fixture was edited during this close.

The sweep used `falcon` (Linux 6.12.86, 22 CPUs), Rust 1.98.1, the owner's `target/` and `TMPDIR`, default cargo jobs/test threads and no imposed memory cap. Shared `ssp-test-postgres` stayed up. [Post-run `ss` evidence](b4-data/refresh-58b59d3/e2e-port-after.log) finds no listener; TCP TIME_WAIT was not treated as a server. Syntax/ShellCheck error-severity/path/validate checks pass on 17 release scripts; both env examples retain the same 33 keys. Cargo audit checked 357 dependencies against 1,403 advisories, with no vulnerability and only the existing informational `paste` warning; npm's production audit has zero vulnerabilities. No image or `beonedge` evidence was required or run.

## The scoped checklist

Source paths below are under `crates/ssp-core/src/`; test paths under `tests/unit/core/`. Every original DATA item remains present; the [80-case proof index](b4-data/assertion-proofs.json) gives current paths/functions and committed capture locations without repeating the assertions.

| Item | Built interface and exact test names |
| --- | --- |
| Selected matrix day, own headers and sizing | `archive/matrix/{day,plan}.rs`; `archive/matrix/day.rs::every_kept_frame_holds_every_value_its_rows_were_written_with`, `a_row_is_read_by_its_symbol_in_each_frame_s_own_segment`; `archive/matrix/plan.rs::a_day_holds_the_bytes_its_plan_names_before_its_cells_exist` |
| Multiple sources, one budget | `clock/sources.rs`; `a_date_opens_its_chain_and_its_matrices_together`, `a_date_without_one_of_its_sources_is_refused_naming_it`, `one_budget_holds_every_source_of_a_date` |
| Matrix view and B3 ids | `view.rs`, `view/matrix.rs`; `at_every_second_each_source_shows_only_its_frames_at_or_before_it`, `futures_by_slot_and_by_expiry_and_each_spot_under_b3_s_ids`, `a_stock_s_view_has_no_chain_and_still_shows_its_matrices` |
| Derived bars, alignment, flags and close | `view/bars.rs`; `bars_are_aligned_to_09_15_and_a_second_before_it_is_in_no_bar`, `the_session_s_close_cuts_the_last_window_into_a_partial_bar`, `a_bar_is_seen_only_from_the_first_second_after_its_window` |
| Source-specific series and closed prefixes | `view/series.rs`; `a_tracked_bar_is_visible_only_after_its_window_and_rewinds_with_the_view`, `option_samples_use_each_visible_frames_own_strike_axis_and_volume`, `matrix_series_keep_their_own_sampling_clock_and_unknown_rows`, `a_matrix_future_series_resolves_its_expiry_in_each_frame` |
| Warm-up, prior-only days and actual closes | `view/warmup.rs`; `warmup_discovers_newest_first_but_exposes_samples_oldest_first_one_day_at_a_time`, `the_first_archive_day_leaves_warmup_short_and_never_opens_today_or_tomorrow`, `warmup_uses_each_dates_configured_close_and_names_a_missing_close`, `a_source_that_returns_a_later_day_cannot_seed_warmup` |
| Second/day/gap/backward boundaries | `view.rs`'s carried A3 tests and `view/matrix.rs::rewinding_recomputes_each_source_and_an_uncaptured_second_is_a_gap`, `a_sources_view_sees_only_the_day_the_clock_handed_out` |
| Prefetch unreachable; no third day | `clock.rs`, `clock/sources.rs`; `the_clock_never_holds_a_third_day`, `the_prefetched_day_is_handed_out_only_when_the_clock_reaches_it` |
| Greeks only from the visible frame | `greeks.rs`; `greeks_are_priced_from_the_frame_the_view_shows_and_never_a_later_one` |
| Replay speeds, fractions, seeks and end | `clock/replay.rs`; `the_only_replay_speeds_are_one_two_five_ten_thirty_and_sixty`, `nanosecond_ticks_accumulate_exactly_at_every_allowed_speed`, `seeking_outside_the_day_is_refused_without_changing_the_view`, `manual_moves_clear_fraction_and_seeking_the_last_second_pauses`, `reaching_the_last_second_pauses_and_never_advances_into_another_day` |
| Candle-file close | C1's real-file reader (BAR-4), explicitly outside this DATA part; not silently declared tested/built |
| Evidence and documentation | This report, the immutable [index](b4-data/README.md), [build log](../../build-log.md#b4-datas-part-the-view-clock-and-derived-bars-2026-11-03), simulator §2/3/7/11 and the current status/index/code-check documents |

## Review and correction record

The [original review capture](b4-data/history/review-original.txt) at `0a07eee` requested three DATA changes and separately identified PRODUCT V1. The [focused follow-up capture](b4-data/history/review-followup.txt) and [JSON](b4-data/history/review-followup.json) approve all four findings at `a092dda`; these commits remain ancestors of the checked code. No new broad review occurred.

| Finding | Commit and retained proof |
| --- | --- |
| D1, complete source identity across rereads | `7d2cd43`: streaming SHA-256 of all decompressed bytes and header identity before projection, in both matrix and chain planners. [12 assertion REDs](b4-data/proofs/fixes/D1-red-cases.log) and [12 GREENs](b4-data/proofs/fixes/D1-green-cases-final.log) |
| D2, volume independent of LTP | `5de7088`: actual captured bases/endpoints, unpriced-window bases, unknown endpoints and fall/recovery. [Eight new REDs](b4-data/proofs/fixes/D2-red.log) and [GREEN with the original volume test](b4-data/proofs/fixes/D2-green.log) |
| D3, relative warm-up source identity | `a092dda`: validate chain underlying, name absent/foreign chains, retain shortages and older matching/explicit matrix history. [Seven REDs](b4-data/proofs/fixes/D3-red.log) and [seven GREENs](b4-data/proofs/fixes/D3-green-final.log) |
| V1, separate PRODUCT test support | `6a58938`: deterministic configured-worker test clock; no production hold change. Captured [open](b4-data/history/product-v1/green-open.log)/[closed](b4-data/history/product-v1/green-closed.log) GREENs and their REDs are retained; current Python coverage passes |

**53 original proofs plus 27 fix cases are retained, not re-executed.** The original invalid overflow/unwrap-only diagnostics are not promoted into proof; corrected assertion/harness captures and restoration hashes stay with the original index. The old failing Python sweep and [provider-quota capture](b4-data/history/provider-failure.txt) remain historical evidence, not current blockers or claims that provider quota was fixed.

## Current decisions and remaining work

- Operator changes `b04a0ad`/`34238a0` and DATA additions survived the preserving rebase together; no whole side was taken and no code changed for those documents.
- SRC-7 is A1 as built: any schema-1 segment makes the whole day `axis_untrusted`; no axis is rebuilt. SPEC-5 is T6 as built: failed filters block only new/re-entries, preserving held risk, exits and real P&L.
- SIM-6 (intrinsic exercise STT) and SIM-7 (nearest-paisa proxy, ties away) are **decided, not implemented here**; ENGINE must implement them before its B4 close. No question is open; next36.
- DATA is ready for the parent's **B2 handoff**, then B10. B2 storage/transcoding, ENGINE's fills/runs/indicators, PRODUCT's replay session/publication/seek reset and C1 candles remain separate work.
- No push, deploy, export, sudo, `.env` access, archive write, source/fixture edit or worktree removal occurred. Every workflow/proof folder is retained under the current scratch rule.

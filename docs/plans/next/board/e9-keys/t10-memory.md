# T10: memory: next-day reads for every source, the allocator option, memory figures, heap ceilings

**Task:** E9 T10. **Who:** the cloud. **Depends on:** T9 (the registry is gone, so what is measured is the new design).

**Measured, and fixed by KQ25:** a big day file streams at about 160 MB/s with one read in flight, and parallel reads add nothing. **Build no bounded-reads machinery.** The day budget is 160 MiB per open day, at most two open, and it does not change here.

Lines cited are at `ec13969`.

## What exists

- **The clock prefetches the next day** (`crates/ssp-core/src/clock.rs:93-110`). `next_day_or_stop` takes the prefetched `Opening` when its date matches, else starts one (`:95-98`). It starts the next day's open on its own thread (`clock/opening.rs:21-35`) only when the previous day's `Arc` was released before the call (`previous_released`, `:101-108`). `open_days()` (`:112-114`) is at most 2.
- **Every run path goes through it.** The `Opens` impls a run reads:
  - archive days: `DaySource`, `clock.rs:117`; `clock/sources.rs:180` `Sources`;
  - store days: `store/day_source.rs:167` `StoredDaySource`, `:197` `StoredSources`, chosen by `backtest/run_source.rs:47`;
  - candle days: `candles/path_source.rs:271` `PathSource`, `candles/stock_source.rs:364` `StockSource`, `backtest/candle_stock.rs:53`;
  - hybrid days: `backtest/hybrid_days.rs:43`;
  - another index's VIX: `backtest/vix.rs:29`, a second clock;
  - `exposure/step.rs:45` and `exposure/minutes.rs:127`.

  Per-second, store, candle and hybrid runs all walk `backtest/walk.rs:88` `walk_wave` (called from `days.rs:130`, `candle_run.rs:313`, `candle_stock.rs:95`, `hybrid.rs:123`), which calls `next_day_or_stop` at `:201-203` and each VIX clock through `vix.rs:70-92`. A sweep's windows have their own loop (`backtest/window.rs:34-38`, clock made at `:86`), and so does a market read (`exposure/walk.rs:42-44`). Whether a path keeps the previous day (or its VIX day, `backtest/prior.rs:58`) alive past that call is not tested. If it does, its next day opens cold.
- **What a run reports:** `Simulated.largest_day` (`backtest/days.rs:39`) reaches `check run`'s report (`ssp-app/src/check_run_report.rs:30`, `check_run.rs:191`, `:279-288`).
- **The allocator** is glibc's. `ssp-feed` runs with `MALLOC_ARENA_MAX=1` and `MALLOC_MMAP_THRESHOLD_=131072` (`release_manager/stacks/strategy_space/compose.strategy_space.yml:221-224`). The analysis child sets `MALLOC_ARENA_MAX=1` itself (D4). `ssp-app` sets neither: the app's environment is `:87-118` live and `release_manager/stacks/strategy_space_test/compose.ssp_test.yml:108-130` on the test stack.
- `tests/release/live_candles.sh:104-106` pins the live app's environment keys. `tests/release/test_stack_profile.sh:105-108` checks two of the test app's.
- **The image:** `docker/app.Dockerfile:9-18` builds `cargo build --release --locked -p ssp-app` on `rust:1.98-trixie`. `release_manager/lib/ops_export.sh:165` passes only `CARGO_BUILD_JOBS` as a build arg.
- **The workspace denies `unsafe_code`** (`Cargo.toml`, `[workspace.lints.rust]`), and rule 15 forbids `#[allow]`. So no `unsafe impl GlobalAlloc` can be written here, and no test adds a counting allocator crate: memory is measured from outside, by spawning the real binary and reading its `VmHWM`, as T7 does for `ssp-feed`.
- **`ssp-app check scan`** (T6) runs a scan and builds the catalogue over folders, writes nothing, and prints one JSON line with its `vm_hwm_kib` (`peak::peak_rss_kib`, moved there in T6a). `tests/integration/app/check.rs` spawns `CARGO_BIN_EXE_ssp-app` for the checks.
- **Admin → Storage** (`ui/src/pages/admin/AdminStoragePage.tsx`) reads `GET /api/v1/admin/storage` (`crates/ssp-app/src/admin/storage.rs:110`, admin only). It shows the store's budget and a `Disks` panel, with "not measured" for an unknown figure. Admin → System → Service health (`/admin/health`) reads the public `/health`, which must not carry machine figures.
- `crates/ssp-app/src/http.rs` is 398 lines.

## What to build

### 1. Next-day reads for every source

1. `Clock` counts the days it opened cold: `cold: u32`, raised in `next_day_or_stop` when the day was not the prefetched one. The clock's first day does not count. Read it with `pub fn days_opened_cold(&self) -> u32`.
2. `walk_wave` sums the run's clocks, the main one and each VIX clock, into `Simulated.days_opened_cold: u32`, beside `largest_day`. `window.rs` (a walk-forward's windows) carries its clock's count out the same way, so its test can read it. `check run` reports it as `"days_opened_cold"` in its JSON and in its summary line (`check_run.rs:279-288`). That is the field's reader (rule 15), and the local session's measure on `beonedge`.
3. Run the tests below. Where a path opens cold, find what keeps the previous day (or its VIX day) alive when `next_day_or_stop` is called, and release it before the call. Do not widen the clock past two open days. If a path must keep the previous day by design, leave it, and name it and its count in the report.
4. A replay's `+1d` and the simulator's day picker open one day on demand. They are out of scope.

### 2. The allocator option

1. Root `Cargo.toml` `[workspace.dependencies]`: `tikv-jemallocator` and `tikv-jemalloc-ctl` (current releases). `crates/ssp-app/Cargo.toml`: both `optional = true`, and `[features] jemalloc = ["dep:tikv-jemallocator", "dep:tikv-jemalloc-ctl"]`. It is off by default.
2. `crates/ssp-app/src/main.rs`: `#[cfg(feature = "jemalloc")] #[global_allocator] static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;`. This holds no `unsafe`.
3. `docker/app.Dockerfile`: in the build stage, `ARG SSP_APP_FEATURES=""`, and the build runs `cargo build --release --locked -p ssp-app ${SSP_APP_FEATURES:+--features "$SSP_APP_FEATURES"}`. The local session builds the second image with `docker build --build-arg SSP_APP_FEATURES=jemalloc -f docker/app.Dockerfile -t ssp-app:<tag>-jemalloc .`. jemalloc's build needs `make` and a C compiler, which `rust:1.98-trixie` has. Do not change `ops_export.sh`.
4. `.github/workflows/ci.yml` (beside `:93`) and `tools/ci/local.sh` (beside `:181`) gain `cargo clippy -p ssp-app --features jemalloc --all-targets --locked -- -D warnings`, so the feature does not rot.
5. `cargo audit` stays clean. Both crates are in `Cargo.lock` whether or not the feature is on.

### 3. Memory figures, where admins look

1. `crates/ssp-app/src/memory.rs` (new):
   - `pub const CGROUP_ROOT: &str = "/sys/fs/cgroup";`
   - `pub enum Figure { Bytes(u64), Unknown(&'static str) }`
   - `pub fn cgroup_figures(root: &Path) -> (Figure, Figure)`, the current and the peak:
     - no `root/cgroup.controllers`: both unknown, `cgroup_v1` if `root/memory` is a folder, else `no_cgroup`;
     - `cgroup.controllers` but no `memory.current`: both unknown `no_container_cgroup` (the host's own root: the app is not in a container);
     - `memory.current` read as a trimmed `u64`, else `unreadable`;
     - `memory.peak` the same, or `no_memory_peak` when the file is missing (kernels before 5.19).

     A figure is never 0 unless the file says 0 (rule 5).
   - `allocator_figures()`: with the feature, `tikv_jemalloc_ctl::epoch::advance()`, then `stats::allocated` and `stats::resident`, either unknown as `jemalloc_unread` on an error. Without it, `Allocator::System`.
2. `admin/storage.rs:110` `overview` adds `"memory"`:
   ```json
   {"current_bytes": 1234|null, "current_unknown": null|"cgroup_v1"|…, "peak_bytes": …, "peak_unknown": …,
    "allocator": "system"|"jemalloc", "allocated_bytes": …|null, "resident_bytes": …|null, "allocator_unknown": null|"jemalloc_unread"}
   ```
   Under `system`, `allocated_bytes` and `resident_bytes` are null. This is the app's container only.
3. The dashboard:
   - `ui/src/api/types/admin.ts` `StorageOverview` gains `memory: MemoryFigures`.
   - `ui/src/pages/admin/MemoryPanel.tsx` (new) sits beside `Disks` on `AdminStoragePage.tsx`. Its rows: "In use now", "Peak since the container started", "Allocator" ("the system's (glibc)" or "jemalloc"), and with jemalloc "Allocated" and "Resident". Bytes are shown through `bytesText`.
   - Unknown figures are worded:
     - `cgroup_v1`: "unknown: the host runs cgroup v1";
     - `no_cgroup`: "unknown: no cgroup is mounted";
     - `no_container_cgroup`: "unknown: the app runs outside a container";
     - `no_memory_peak`: "unknown: this kernel keeps no peak (Linux 5.19 and later do)";
     - `unreadable`: "unknown: the file could not be read";
     - `jemalloc_unread`: "unknown: jemalloc did not answer".
   - Sizes in `rem`, both themes (UI-1, UI-2).
   - Admin → Storage is where an admin reads the machine's room. It already measures the disks, and its route is admin only.
4. `http.rs` gains no route.

### 4. `MALLOC_ARENA_MAX=1` on `ssp-app`

- Add `MALLOC_ARENA_MAX: "1"` to the `app` service's environment in both compose files. It has a comment line like the feed's (`:221-222`): freed memory otherwise stays in each thread's arena (D4, E9). jemalloc ignores it.
- `tests/release/live_candles.sh:104-106`: the expected keys begin `MALLOC_ARENA_MAX` (jq's `keys` sorts it first).
- `tests/release/test_stack_profile.sh`: a new `check` that the test app's `MALLOC_ARENA_MAX` is `1`.

### 5. A memory-ceiling test of the scan (the README's acceptance 8)

1. **No allocator crate and no `unsafe`.** The test spawns the real binary, `ssp-app check scan --archive tests/fixtures/archive --candles <root>` (`CARGO_BIN_EXE_ssp-app`, `SSP_DATABASE_URL` unset), and reads the `vm_hwm_kib` of the JSON line it prints: the process's peak after the scan and the catalogue build.
2. **Where:** `tests/integration/app/scan_memory.rs` (new), a module of the `app` test target, as `check.rs` is. Each figure is the child's own peak, so tests running beside it in the parent do not count.
3. **What is measured:** the candle root is a temporary copy of `tests/fixtures/candles/SIDS`, which holds CHAIN, EQUITY, FNO and FUTURES files. "Doesn't grow" is proved by adding fixture contracts to a second copy (test 6).

## Tests

1. `tests/unit/core/backtest/prefetch.rs` (new; with `mod` lines in its parent), `every_run_path_opens_each_day_after_the_first_prefetched`. One fixture run per path, each over two or more days, each asserting `days_opened_cold == 0`:
   - a per-second archive run (example A over its two fixture days);
   - a store-backed run (a store built in a temporary folder, as the store-backed tests do);
   - a candle index run (`tests/fixtures/candles/RUN`, five days);
   - a candle stock run (`OHLC/1MIN/EQUITY`, 2024-03-27 and 28);
   - a hybrid run (`HYBRID`);
   - a run whose VIX comes from another index's chain;
   - a walk-forward of two windows over the per-second fixture days (`window.rs`).

   **Control:** a path that opens cold fails first, and its fix makes it pass. If every path passes at once, break `next_day_or_stop`'s prefetch by hand (never start it) and see each case fail on its count.
2. `tests/unit/core/clock.rs`, `a_day_not_prefetched_is_counted_cold`: with the previous day held across the call, `days_opened_cold` is 1; released, it is 0. **Control:** a counter left at 0 fails it.
3. `tests/unit/app/memory.rs` (new), `the_cgroup_figures_read_each_case_by_name`. Over temporary folders: v2 with `memory.current` `123456\n` and `memory.peak` `234567\n` reads both. Each other case reads its unknown by name: v2 without `memory.peak` (`no_memory_peak`), v2 with no `memory.current` (`no_container_cgroup`), a `memory/` folder (`cgroup_v1`), nothing (`no_cgroup`), `memory.current` holding `x` (`unreadable`). **Control:** a reader that answers 0 for a missing file fails it.
4. `tests/integration/app/admin_storage.rs` (or the storage tests that exist): `the_storage_overview_names_the_memory_figures`. `memory` holds each field, a figure is a number or null with its reason, `allocator` is `system`, and a plain user gets 403. With `--features jemalloc` (run once, reported), `allocator` is `jemalloc` and `resident_bytes >= allocated_bytes > 0`.
5. `ui/tests/pages/admin/MemoryPanel.test.tsx` (new): known figures read in bytes, each unknown reads its words, and no row reads `0 B` for an unknown. **Control:** a panel that prints `null` or 0 fails it.
6. `tests/integration/app/scan_memory.rs`:
   - **Each figure is a median of three:** the test runs each `check scan` three times and takes the median `vm_hwm_kib`, so one noisy run does not decide it. The commit body gives all three of each.
   - `the_scan_and_catalogue_over_the_candle_fixtures_stay_under_their_ceiling`: over root A, a copy of `SIDS`, the median is at most `SCAN_PEAK_CEILING_KIB`. That is a fixed constant: the measured median doubled and rounded up to a power of two. The commit body gives both.
   - `the_scan_does_not_grow_with_the_contracts_its_files_hold`: root B is A plus 1,000 stock folders under `1MIN/CHAIN/NSE` (`ZZ0001` to `ZZ1000`), each holding the widest chain fixture (`PATH/1MIN/CHAIN/NSE/NIFTY/2026/2026-08-31.bin.zst`, 21,161 bytes) under A's date, `2026/2026-10-29.bin.zst`. The EQUITY records list none of them, so the scan leaves them out by name (T6 step 5) and opens none. B holds far more contracts than A. Assert `median(B) − median(A) ≤ 1,024 + median(A) / 20` (KiB): 1 MiB plus 5% of A's peak, room for the listing's 1,000 more places, the summary's left-out lines and a run's noise, not for any contract.
   - **Control:** with the scan made by hand to read each candle file's header and keep its contracts' keys, B's median exceeds A's by more than that allowance and the test fails. If it does not, add folders to B until it does, and give the figures in the commit body.
7. `tests/release/live_candles.sh` and `test_stack_profile.sh` pass with the new key. The cloud runs them if its shell can, else the report says so.

## Acceptance

1. Every run path's fixture run opens each day after the first prefetched (`days_opened_cold == 0`), and `check run` prints the count.
2. `cargo build -p ssp-app --locked` links no jemalloc (`cargo tree -p ssp-app -e normal` shows no `tikv-jemallocator`). `cargo clippy -p ssp-app --features jemalloc --all-targets --locked -- -D warnings` passes. `cargo audit` is clean.
3. Admin → Storage shows the app's memory. On cgroup v1 or outside a container each figure reads unknown by name, never 0.
4. The scan memory test passes, measured by `VmHWM` with no allocator crate and no `unsafe`, each figure the median of three runs. Its ceiling is a constant, and contracts the scan does not open do not raise its peak by more than 1 MiB plus 5%.
5. Both compose files set `MALLOC_ARENA_MAX=1` on `ssp-app`, and the env-key tests know it.
6. No new code bounds or parallelises reads.

## Out of scope

- Building both images, measuring them on `beonedge`, and choosing the default allocator: the local session. The winner becomes the default in the bug-fix round (KQ26).
- `ssp-feed`'s allocator. The docs: T11, the build arg and the figures included.

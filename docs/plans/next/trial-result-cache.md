# Trial result cache: a plan

**Not built now** (2026-12-22): the [E27 read-once plan](board/e27-read-once/README.md) decides against a trial memo for now and keeps the corrected key for later in its [cache.md](board/e27-read-once/cache.md) (b).

**Status: proposed 2026-12-21 by the cloud agent, for the operator and the local agents to review. Plan only: no code, no migration, no decision record and no question row yet; the operator decides how it is built.** Read against `main` at `c19568b`, and checked against `890d139` (engine 1.5.0) the same day: 1.5.0 adds one more set of files a candle run reads (section 2.2), and nothing else here changes. It follows section 9.3 of the [I/O audit](../../engine/reports/2026-12-21/io-audit.md): the operator asked on 2026-12-21 for a plan of a small Postgres table that remembers finished trials, so a trial whose every input is the same is never run twice.

## 0. The plan in three sentences

When a run or a sweep trial finishes, record in Postgres a key that names everything that decided its result, plus a list of every data file it actually opened with each file's fingerprint, and point the key at the results folder that already holds its files. Before a run or a trial starts, work out the same key; on a match, check that every listed file still has the same fingerprint, and if so reuse the folder instead of walking the days. Any change to the strategy, the run's settings, the admin rows, the data or the engine's code gives a different key or a failed check, so a stale result is never reused.

## 1. What it saves, and what it does not

- **Saves:** a sweep re-run over the same range (a grid run again after a small change keeps most of its trials), the same strategy version re-run over the same range, a walk-forward re-run, and the in-sample trials shared by two walk-forward plans over the same windows. Each hit skips the whole walk: on a per-second NIFTY run that is about 0.43 s a day (audit section 9.1).
- **Does not save:** a first run, a run over a new range, any run after the engine is rebuilt (the engine's code fingerprint is in the key, section 2.3), or an adjustment (a view over a finished run is already cheap and never reruns the days).

## 2. The key

The key has two parts: a **lookup key** worked out before the run from what the request and the database already know, and an **input manifest** that only the run itself can list, checked on a hit.

### 2.1 Lookup key: SHA-256 over one canonical byte string

Built from these parts, each in a fixed order, each tagged with its name and a length so two parts cannot run into each other:

| Part | What goes in | Why |
| --- | --- | --- |
| `cache_schema` | the cache's own version, starting at 1 | lets a change to how the key is built miss every old row |
| `engine` | the code fingerprint of the binary (section 2.3) | any engine change, however small, must miss |
| `document` | the resolved strategy document: the trial's parameter values applied (`trials::trial_document`), serialised canonically (section 2.4) | two trials with the same values are the same trial; a parameter renamed but equal is not, which is safe |
| `run_fields` | every field the run takes beside the document: date from and to, data mode, bar timeframe, fill model, fill delay seconds, capital, benchmark Sharpe, include untrusted days, special sessions, and for a sweep trial the embargo and entries end | everything `RunRecord` records as an input (`backtest/run.rs:270-300`) |
| `admin` | a hash of each admin row set the run is given, as `RunInput` holds it: risk-free rates, sessions, holidays, lot sizes, charges, brokerage plan, tick sizes, freeze quantities | an edited or newly imported rate changes the key (rates arrive whenever no session is open, D76) |
| `market` | a hash of the market rows and minute rows the run is given (`builder_tables.rs:103-133`) | these come from the scan; a rescan that changes them changes the key |
| `owner` | the owner's id, unless the operator decides on sharing across users (section 8) | keeps one user's results out of another's runs by default |

Rows are hashed in their primary-key order, each column in a fixed order, with nulls written as an explicit marker. Audit-only columns (`entered_by`, `verified_at` and the like) are left out unless the engine reads them.

### 2.2 Input manifest: what the run actually opened

The set of files a run reads depends on its document (warm-up days before the range, earlier sessions' spot files for a daily bar (SPEC-43), NIFTY's chain for another index's VIX, matrices, candle trees, Dhan tick files, earlier days for an indicator profile). Predicting that set before the run would duplicate the engine's own logic and could drift from it. So the run **records** it:

- During the walk, every opener (`archive::once`, the matrix plan, the store's `DaySource`, `candles::read`, `ticks`, and since 1.5.0 `candles::daily::DailySpots`, which reads each earlier session's `1MIN/INDEX` spot file for daily bars) adds `(relative path, size, mtime in nanoseconds, content check)` to a per-run list. The content check is the segment's CRC or the store's provenance fingerprint where one exists (`store/provenance.rs:129`); otherwise a SHA-256 of the file taken once at scan time and kept with the scan record.
- At the end, the list is sorted and hashed. The list goes into the run folder as `inputs.json`; the database keeps its hash.
- **On a hit,** every listed file is checked against the disk by size and mtime (a stat, about 1 ms or less a file), and against the scan's stored content check. Any difference, or a missing file, is a miss.
- Manifests repeat across a sweep (every trial of one sweep opens the same files), so they are stored once by hash (section 3).

### 2.3 The engine's code fingerprint

`ssp_core_version` (`CARGO_PKG_VERSION`, 1.4.1 today) is not changed by every code change, so it cannot be the engine part. Use the repo's own code fingerprint instead: the last commit that touched any code path (`RULES.md`, "The code-check record"), baked into the binary at build time. A build from a tree with uncommitted changes, or with no commit baked in, **turns the cache off** for that binary: it neither reads nor writes rows.

### 2.4 Canonical JSON

The document is serialised from the parsed `Document`, not from the stored text, with object keys sorted, no whitespace, numbers in one fixed form (the spec's decimal text, which the parser already keeps exact), and defaults filled in, so that two documents that run the same way and differ only in spelling or key order hash the same. A test fixes the bytes of a few documents so a serde or crate upgrade that changes them fails loudly (section 7).

## 3. What is stored

Two tables and one file per run. Nothing about the results themselves is copied: they stay in the run folder.

```sql
create table trial_cache (
    key bytea primary key,
    key_parts jsonb not null,
    manifest_hash bytea not null references trial_inputs (manifest_hash),
    run_id uuid not null references runs (id) on delete cascade,
    owner_id uuid not null references users (id),
    engine text not null,
    created_at timestamptz not null default now(),
    last_hit_at timestamptz null,
    hits bigint not null default 0
);
create index trial_cache_by_run on trial_cache (run_id);

create table trial_inputs (
    manifest_hash bytea primary key,
    files bigint not null,
    created_at timestamptz not null default now()
);
```

- `key_parts` holds the hash of each part of section 2.1 separately, so a miss can say which part differed (useful when someone expects a hit).
- The full canonical document bytes are already in the run folder's `run.json`; the hit check compares them byte for byte as a second guard (section 6).
- `inputs.json` in the run folder holds the manifest's file list; `trial_inputs` keeps only its hash and size.

**Size.** A `trial_cache` row is about 300 bytes; a sweep of 200 trials adds about 60 KB. A manifest file for a 250-day run over two sources is about 250 × 2 × ~80 bytes ≈ 40 KB, written once per run folder. Ten thousand trials is a few MB in Postgres, well inside the 1 GiB container.

## 4. Where it plugs in

### 4.1 A single run (`builder_run`)

1. The job builds `RunInput` as now, works out the lookup key, and looks it up.
2. **Hit:** check the manifest (section 2.2). If it holds, the new run gets its own row and folder like any run, with its files hard-linked from the cached run's folder (copy if links fail), `run.json` rewritten only where it names the run (its id, name, created time), and `reused_from` set to the cached run. Its base view and analyses come with it; analyses are already keyed by view, so the worker does nothing new.
3. **Miss:** run as now, then write the manifest and insert the row, in the same transaction that marks the run done.

### 4.2 A sweep or a walk-forward

1. Before waves are formed, look up every trial's key in one query.
2. Trials with a valid hit get their folders linked as above and are marked done at once; only the misses go into waves (`trials::run_trials`), so a sweep with 180 of 200 trials cached runs 20.
3. The sweep's `summary.parquet` and validation tables are built from all trial folders as now, so the hits and the new runs read the same way.
4. Embargo reruns (`purge::again`) key on the shortened document (its `entries_end` is in `run_fields`), so a rerun can hit too.

### 4.3 What never uses it

Cancelled, failed or stopped runs are never inserted. A run whose manifest lists a file the scan has not fingerprinted is never inserted. Replays and adjustments do not use it.

## 5. How a hit is shown

- The run and the trial get `reused_from uuid null` (a migration on `runs`). The run page shows one line under its title: "Same inputs as <run name> from <date>: results reused, not run again", linking that run. Sweeps show how many trials were reused in their progress line.
- `check run` prints `reused_from` and the key in its report, and takes `--no-cache` to force a fresh run.
- Run setup and sweep setup get a "Run again even if cached" box, off by default.
- **The trial ledger counts a reused trial like a run one.** A configuration tried again is still a trial for the multiple-testing figures (`trial_ledger`, `family_trial_counts`, PBO and the deflated Sharpe), so the is-it-real numbers do not change because a result was reused. Whether a re-run of the identical trial should count twice is the operator's (section 8).

## 6. Collisions and safety

- **Hash collisions:** SHA-256 over the canonical bytes; a chance collision is not a practical risk. As a second guard on every hit, the stored `run.json`'s document and run fields are compared byte for byte with the new request's canonical bytes; any difference is a miss and is logged as a key fault.
- **Missed input (the real risk):** a new field added to `RunFields`, `RunInput` or the admin tables but left out of the key would let a changed input reuse an old result without anyone noticing. Guard it in code: the key builder destructures `RunFields` and each admin row type completely (`let RunFields { a, b, c } = fields;`), so a new field fails to compile until it is placed in the key or explicitly marked as not changing results.
- **Data rewritten in place:** caught by size, mtime and the scan's content check. A file rewritten with the same size and mtime but different bytes is caught only by the content check, which is why the scan's hash is part of the manifest.
- **Deletes:** deleting a run cascades its cache row (`on delete cascade`). Linked files survive in the other folder because hard links count references.
- **Turning it off:** an admin setting `trial_cache` (on, off) read at every lookup, like `market_hours_hold`; off makes every lookup a miss and writes nothing.

## 7. Tests

Written first, each seen failing on its assertion (rule 12):

- Identical rerun on the fixture archive: a hit, and every file of the new folder byte-identical to a fresh run's (fresh run made with `--no-cache`).
- One test per key part: change only that part (a parameter value, a fill delay, a rate row, a session row, a lot row, a charge row, the brokerage plan, the engine fingerprint, the owner) and assert a miss naming that part.
- Manifest: touch one listed file's mtime, change its bytes keeping size and mtime, delete it; each a miss.
- Warm-up and VIX files: a strategy that warms over days before the range, and a BANKNIFTY strategy reading NIFTY's VIX; change only those earlier or other files and assert a miss.
- Canonical bytes: fixed bytes for three documents (example A, a sweep trial, a candle strategy), and two spellings of one document hashing the same.
- Exhaustive destructuring compiles only with every field placed (a compile-fail test or a review check).
- Sweep: 200 trials, 180 cached; assert 20 run, the summary equals a full fresh sweep's, and the ledger counts 200.
- Dirty-tree build: cache off, nothing read or written.
- Delete a cached run: the row is gone, the reused run's files still read.
- Journey: run a small sweep twice; the second shows the reused line and finishes without walking days.

Files: new `tests/unit/core/backtest/cache_key.rs`, `tests/integration/app/trial_cache.rs`, and the existing `sweep_job.rs`, `walk_forward.rs`, `runs_reads.rs`, `check_run.rs`; journeys `sweepSetup.spec.ts`, `journey.spec.ts`.

## 8. Decisions for the operator

1. **Build now or after the audit's fixes?** The audit's fixes make every run cheaper; this makes repeated runs free. They do not depend on each other, but the engine fingerprint means every engine change empties the cache, so its value grows once the engine changes less often.
2. **Share across users?** Per owner by default. Sharing would let one user's identical run reuse another's results; it reveals nothing the shared read-only results do not, but it is a choice.
3. **Ledger counting:** a reused identical trial counts as a trial again (the proposal), or counts once per distinct key.
4. **Content check at scan time:** hashing every archive and candle file once when it is scanned adds scan time (a 26 MB chain file is about 0.05 s of SHA-256, estimate); the alternative is size and mtime only, which misses a same-size rewrite in the same nanosecond.
5. **Hard links or references:** linking files into a new folder (proposal) keeps every run self-contained; pointing at the old folder saves the links but ties the new run to the old one's life.

## 9. Phases

1. Engine fingerprint baked into the binary, canonical document bytes, the key builder and its tests (no table yet).
2. The input manifest recorded by every opener and written as `inputs.json` (useful on its own: a run then says exactly which files it read).
3. Migration for `trial_cache`, `trial_inputs` and `runs.reused_from`; single runs look up and insert.
4. Sweeps and walk-forwards filter hits before forming waves.
5. Dashboard line, setup boxes, `check run --no-cache`, the admin setting.

# Python strategies: a plan

**Status: planned 2026-10-29 from the operator's decisions ENG-2, PY-1 and PY-2 ([decisions.md](../decisions.md)); the SDK, the process model and the guardrails are the planning agent's build choices. Who may run Python code is limited by row 22 ([the platform's questions](../../plans/questions.md)). Nothing is built.** A Python strategy runs in the same simulator as a builder strategy ([simulator](simulator.md)): the `ssp` module, built from `crates/ssp-py`, is `ssp-core` itself, so the clock, the view, the fills, the charges and the results are the same code ([architecture](../../plans/next/architecture.md) §2).

## 1. Why, and when to choose it

**Choose the builder** for anything its menus and expressions can say: leg strategies on one underlying, timed or conditional entries, the risk and re-entry rules of [strategy-spec](strategy-spec.md). It runs natively, so a sweep of thousands of trials is cheap (VAL-1).

**Choose Python** when the logic is a program, not a configuration:

- a model: a classifier or a regime model fitted on earlier days and applied causally;
- adjustments: rolling or shifting legs as the spot moves, delta-neutral rebalancing, Greeks-driven hedges (the spec's §11 leaves these out of the builder);
- several instruments at once: signals from stocks' breadth, VIX, the future's basis and the chain together;
- indicators or state the expression language does not have.

**What it costs:** every second (or bar) crosses from Rust into Python, so a Python run is slower than the same strategy in the builder (§3 measures by how much), a sweep is one process per trial, and the author owns the code's correctness. The same rules bind it: no look-ahead (the view is the same), unknown stays unknown, no order path (RULES.md rules 1, 5, 6).

## 2. The SDK

A strategy is a class deriving from `ssp.Strategy`. The worker instantiates it once per job and calls its methods; the instance's attributes are its state.

| Method | Called | For |
| --- | --- | --- |
| `on_start(ctx)` | once, before the first day | subscriptions, reading `ctx.params`, building state |
| `on_day_start(ctx)` | each day that passes the run's data checks | resetting the day's state, `ctx.wake_at(…)` |
| `on_second(ctx)` | each captured second in the session, in `per_second` mode (and `hybrid`, for stops) | the strategy's decisions |
| `on_bar(ctx)` | each candle close in `ohlc` and `hybrid` mode | decisions on candles |
| `on_fill(ctx, fill)` | after each of its fills, before `on_second` of that second | recording entries, setting stops |
| `on_day_end(ctx)` | after the day's last second and any settlement | the day's bookkeeping |

**Wake-ups** let Rust skip calls: `ctx.wake_at("09:20:00")`, `ctx.wake_every("1m")`, `ctx.wake_on_cross(security_id, level_paise, check_on="ltp")`, `ctx.wake_on_fill()`. A strategy that declares none is called every second. Wake-ups change speed only, never results: the parity test (§7) runs a strategy with and without them.

**What `ctx` gives** (the same view as the builder's; [simulator](simulator.md) §3):

| Member | Returns |
| --- | --- |
| `ctx.date`, `ctx.time`, `ctx.dte`, `ctx.weekday` | the trading date; the second (seconds since 00:00 IST); DTE (simulator §2); `"mon"`…`"fri"` |
| `ctx.params` | the run's parameter values (§6), a sweep's trial values |
| `ctx.chain(underlying)` | a `Chain` at *t*: read-only numpy views over the frame's own axis (rule 5) |
| `ctx.quote(security_id)` | a `Quote`: LTP, bid, ask and their quantities, five depth levels for futures and stocks, OI, volume, `age` |
| `ctx.subscribe(ids_or_query)` | in `on_start`: the securities (or a `Query` resolved each second) whose data the strategy reads; `ctx.subscription_changes` reports a query whose resolution changed |
| `ctx.security(security_id)` | its kind, its key's parts (SID-2), its lot size on `ctx.date` (SIM-4) |
| `ctx.bars(source, timeframe, n)` | the last `n` closed derived bars (BAR-3) in `per_second` mode; `ctx.candles(…)` the broker's in `ohlc` and `hybrid` mode |
| `ctx.ind` | the expression language's indicators over numpy arrays, the same Rust code ([strategy-spec](strategy-spec.md) §8): `ctx.ind.ema(x, 21)`, `ctx.ind.atr(bars, 14)`, … |
| `ctx.positions`, `ctx.mtm`, `ctx.realised` | open positions and the day's P&L, in paise |
| `ctx.buy(security_id, lots, intent)`, `ctx.sell(…)`, `ctx.exit(position_id)`, `ctx.exit_all()`, `ctx.cancel(order_id)` | orders, with the simulator's intents: `Market()`, `Limit(price_paise)`, `StopMarket(trigger_paise, check_on)` ([simulator](simulator.md) §4); decided at *t*, filled at *t + 1* |
| `ctx.log(message, **fields)` | a line in the run's event log (rate-limited, §5) |
| `ctx.rng` | a `numpy.random.Generator` seeded per trial, the seed recorded (VAL-1) |

**Unknown stays unknown in numpy too:** price arrays are `int64` paise with a boolean `known` mask beside each (tickvault writes `0` for "no data"; the mask, not the zero, is the truth); IV and Greeks are `float64` with `NaN` for unknown. A strategy that reads a price whose mask is false gets the sentinel and is warned once per day in its log.

**Type stubs** (`ssp.pyi`, shipped in the wheel and served to the editor, §6), abridged:

```python
from typing import Literal, Sequence
import numpy as np, numpy.typing as npt

Paise = int
SecurityId = int
CheckOn = Literal["ltp", "touch"]

class Market: ...
class Limit:
    def __init__(self, price_paise: Paise) -> None: ...
class StopMarket:
    def __init__(self, trigger_paise: Paise, check_on: CheckOn) -> None: ...
Intent = Market | Limit | StopMarket

class Side:
    strikes: npt.NDArray[np.int64]            # shared by both sides: the frame's own axis
    ltp: npt.NDArray[np.int64];  ltp_known: npt.NDArray[np.bool_]
    bid: npt.NDArray[np.int64];  bid_known: npt.NDArray[np.bool_]
    ask: npt.NDArray[np.int64];  ask_known: npt.NDArray[np.bool_]
    bid_qty: npt.NDArray[np.uint64]; ask_qty: npt.NDArray[np.uint64]
    oi: npt.NDArray[np.uint64];  volume: npt.NDArray[np.uint64]
    security_ids: npt.NDArray[np.uint32]
    def iv(self) -> npt.NDArray[np.float64]: ...      # NaN where unknown; computed on first call
    def delta(self) -> npt.NDArray[np.float64]: ...

class Chain:
    underlying: str; expiry: str; time: int; age: int
    spot: Paise; spot_known: bool; vix_x100: int; vix_known: bool
    ce: Side; pe: Side
    def atm_index(self) -> int | None: ...            # nearest listed strike to spot; tie -> lower
    def index_of(self, strike_paise: Paise) -> int | None: ...

class Quote:
    security_id: SecurityId; age: int
    ltp: Paise | None; bid: Paise | None; ask: Paise | None
    bid_qty: int; ask_qty: int; oi: int; volume: int
    depth_bid: npt.NDArray[np.int64]; depth_ask: npt.NDArray[np.int64]   # 5 levels; futures, stocks

class Fill:
    order_id: int; position_id: int; security_id: SecurityId; side: Literal["buy", "sell"]
    quantity: int; price: Paise; time: int; reference_ltp: Paise; flags: Sequence[str]

class Position:
    position_id: int; security_id: SecurityId; side: Literal["buy", "sell"]
    quantity: int; entry_price: Paise; ltp: Paise | None; age: int; mtm: Paise

class Query:
    @staticmethod
    def index_options(underlying: str, strikes: tuple[Literal["atm"], int], sides: Literal["CE", "PE", "both"]) -> "Query": ...
    @staticmethod
    def future(underlying: str, slot: Literal["current", "mid", "far"]) -> "Query": ...
    @staticmethod
    def stocks(symbols: Sequence[str]) -> "Query": ...

class Context:
    date: str; time: int; dte: int; weekday: str
    params: dict[str, float | int | str]
    positions: Sequence[Position]; mtm: Paise; realised: Paise
    rng: np.random.Generator
    def chain(self, underlying: str) -> Chain: ...
    def quote(self, security_id: SecurityId) -> Quote: ...
    def subscribe(self, what: Query | Sequence[SecurityId]) -> None: ...
    def buy(self, security_id: SecurityId, lots: int, intent: Intent = ...) -> int: ...
    def sell(self, security_id: SecurityId, lots: int, intent: Intent = ...) -> int: ...
    def exit(self, position_id: int) -> int: ...
    def exit_all(self) -> list[int]: ...
    def cancel(self, order_id: int) -> None: ...
    def wake_at(self, hhmmss: str) -> None: ...
    def wake_every(self, duration: str) -> None: ...
    def wake_on_cross(self, security_id: SecurityId, level_paise: Paise, check_on: CheckOn) -> None: ...
    def log(self, message: str, **fields: object) -> None: ...

class Strategy:
    params: dict[str, float | int | str]          # declared names and their types; values come from the run
    def on_start(self, ctx: Context) -> None: ...
    def on_day_start(self, ctx: Context) -> None: ...
    def on_second(self, ctx: Context) -> None: ...
    def on_bar(self, ctx: Context) -> None: ...
    def on_fill(self, ctx: Context, fill: Fill) -> None: ...
    def on_day_end(self, ctx: Context) -> None: ...

def at(hhmmss: str) -> int: ...                       # "09:20:00" -> seconds since 00:00 IST
def pct_level(entry_paise: Paise, pct: float, above: bool) -> "Level": ...
class Level:                                          # exact comparison, as the simulator's §5
    def breached_by(self, price_paise: Paise) -> bool: ...
```

`intent` has no silent default in the stored API: the `= ...` in the stubs is `Market()`, written out in the SDK's documentation, because a market order at the next touch is SIM-1's model and not an invented price.

## 3. How it runs

**The loop is Rust's.** The child process calls `ssp.run(job_dir, StrategyClass)`; `ssp-core` walks the days and seconds exactly as the simulator's §1 does, and calls the Python methods with the GIL held. Python never drives the clock, so it cannot ask for a second the view has not reached (rule 6).

**Zero-copy views.** `Chain` and `Side` arrays are numpy arrays over memory `ssp-core` owns (PyO3 with the `numpy` crate), marked read-only. They are valid only during the callback that received them: each `ctx` carries a generation number, and touching a view from an earlier generation raises `StaleViewError`. A strategy that wants to keep data copies it (`arr.copy()`).

**Batching and wake-ups.** Calls are skipped for seconds no wake-up asks for (§2); IV and Greeks are computed only when `iv()` or `delta()` is called, and cached for the frame.

**The overhead to measure** (rule 19, on `beonedge`, recorded in the build log): the cost of one empty `on_second` call, and of one that reads a 101-strike chain. **Target: under 20 µs per call** (-unverified), so a day of about 23,100 calls costs under 0.5 s on top of the simulation itself.

**Determinism.** The child sets `PYTHONHASHSEED=0`, seeds `random` and numpy's global generator with the trial's seed, and pins every numeric library's threads to one (`OMP_NUM_THREADS=1`, `OPENBLAS_NUM_THREADS=1`, `MKL_NUM_THREADS=1`), so a rerun gives the same fills.

## 4. The worker

`ssp-worker` runs `python -m ssp_worker`, a **supervisor** that holds the database credentials and never runs user code. Started without its configuration it logs `worker configuration incomplete` and stays up; configured, it logs `worker waiting for jobs` (the export's acceptance lines, [architecture](../../plans/next/architecture.md) §7).

1. It claims jobs of kinds `python_run` and `analysis` from the `jobs` table (`FOR UPDATE SKIP LOCKED`, woken by `LISTEN ssp_jobs`), at most `SSP_MAX_PYTHON_JOBS` at once, and renews each job's lease while it runs; a job whose lease lapses (a crashed worker) can be claimed again ([architecture](../../plans/next/architecture.md) §3). A `python_run` is a whole run, one trial of a `sweep` or `walk_forward` parent job, or a check (`"mode": "check"`, §6); the parents themselves, and `builder_run`, `transcode` and `registry_check`, are `ssp-app`'s.
2. It writes the job's directory, `/app/data/users/<user_id>/runs/<run_id>/` (a trial's under its sweep's run): `job.json` (the run's settings, the strategy version's source and parameters, and **a snapshot of the admin tables in force** for the run's dates, so the child needs no database), and `strategy.py`.
3. It starts the **child**: `python -I -m ssp_worker.child <job_dir>` under the limits of §5. The child imports `strategy.py`, calls `ssp.run`, and `ssp-core` writes the results ([data-model](../../plans/next/data-model.md) §3) into `<job_dir>/out.tmp/`.
4. When the child exits, the supervisor checks the outputs (every file present, the §5 identity of the simulator recorded as holding), renames `out.tmp/` to `out/`, writes the run's rows (status, the per-run metrics) to Postgres, and keeps the child's stdout and stderr, capped, as the run's log. A failure stores the traceback of the user's own code; nothing about other users is in it.

**`analysis` jobs** run the `ssp_analytics` package on a finished run's Parquet files ([analytics-plan](analytics-plan.md)): no user code, but the same child process and limits, so a heavy analysis cannot take the supervisor down.

**Checks** (`python_run` with `"mode": "check"`) back the editor's Check button (§6): the child imports the strategy and runs it for one short synthetic fixture day, and nothing is kept but its errors. Target: under 5 s (-unverified).

## 5. The sandbox (PY-2): guardrails for colleagues, not a wall for strangers

The child process gets:

| Limit | How | Value |
| --- | --- | --- |
| CPU time | `RLIMIT_CPU` | `SSP_WORKER_CPU_SECONDS` |
| memory | `RLIMIT_AS` | `SSP_WORKER_MEMORY_MIB` |
| wall clock | the supervisor kills the child | `SSP_WORKER_WALL_SECONDS` |
| open files | `RLIMIT_NOFILE` | 256 |
| file size | `RLIMIT_FSIZE` | the run's output cap, 2 GiB (-unverified: measured against a 60-day per-second run) |
| core dumps | `RLIMIT_CORE` | 0 |
| environment | a fresh environment | only `PATH`, `HOME=<job_dir>`, `PYTHONHASHSEED`, the thread pins and `SSP_JOB_DIR`; no database credential and no `SSP_*` secret |
| working directory | `chdir` | the job's directory |
| imports | an audit hook (`sys.addaudithook`) installed before the user's module is imported | refuses `socket`, `subprocess`, `os.system`, `os.exec*`, `ctypes`, `multiprocessing`, and `open` for writing outside the job directory |
| network | the container | `ssp-worker` is attached only to the internal network on which Postgres lives; the child holds no credential for it |
| data | the mounts | `/data/archive`, `/data/store`, `/data/candles` read-only |

**Installed and pinned in the image** (a `uv` lock file, versions fixed by the build and listed in the build log): `numpy`, `pandas`, `polars`, `pyarrow`, `scipy`, `statsmodels`, `scikit-learn`, `arch`, `hmmlearn`, `ruptures`, and `plotly` (analytics only). Nothing is installed at run time; a strategy may import these and the standard library, less what the audit hook refuses.

**Why this is not enough for outsiders** (row 22): every child runs as uid 10001, the same uid that writes every user's results under `/app/data`, so a determined strategy can read another user's files; Python audit hooks are guardrails, which a determined author can get round, not a security boundary; the kernel is shared. **Python strategies are therefore for accounts the admin created** (row 22's conservative reading). Opening them to the subscription product needs at least a per-job filesystem and network namespace, a seccomp profile and a microVM or gVisor runtime, decided in that row.

## 6. Code storage, versions and the editor

A Python strategy is a strategy document of `"kind": "python"`, stored and versioned exactly as a builder document (SPEC-3: every save a new version; a run names the version):

```json
{
  "schema_version": 1, "id": "stg_…", "version": 4, "name": "…", "owner": "usr_…",
  "kind": "python",
  "underlying": { "type": "index", "name": "NIFTY" },
  "data_mode": "per_second", "bar_timeframe": null,
  "session": { "start": "09:15:00", "end": "15:30:00" },
  "capital": { "source": "run" },
  "entry_point": "ShortStraddle",
  "source": "from ssp import …",
  "parameters": { "sl_pct": { "value": 25, "sweep": { "from": 15, "to": 40, "step": 5 } } },
  "slippage": { "extra_pct_of_premium": 0.5 }
}
```

`parameters` and `slippage` mean what they mean in the builder ([strategy-spec](strategy-spec.md) §2): a sweep reaches the class as `ctx.params`, and SIM-3's slippage is the simulator's, not the code's. The source is one file in v1, at most 200 KB (-unverified: a cap for the editor and the database, not measured).

**The editor** is Monaco in the dashboard ([dashboard](../../plans/next/dashboard.md)), with `ssp.pyi` served by `ssp-app` for completion and type hints. **Check** queues a `python_run` in `"mode": "check"` (§4) and shows its errors against the source's lines. Saving does not run anything.

## 7. Parity with the builder

**ENG-2 promises one simulator,** so the build proves it: example A of [strategy-spec-examples.md](strategy-spec-examples.md) as a builder document and as the Python class below, run over the same fixture days, must give **identical fills** (security id, second, side, quantity, price, flags) and identical daily P&L, to the paisa. The test also runs the Python class with its wake-ups removed and expects the same result.

```python
from ssp import Strategy, Context, Fill, Market, Query, at, pct_level

class ShortStraddle(Strategy):
    params = {"sl_pct": float}

    def on_start(self, ctx: Context) -> None:
        ctx.subscribe(Query.index_options("NIFTY", strikes=("atm", 1), sides="both"))

    def on_day_start(self, ctx: Context) -> None:
        self.state = "waiting"                  # waiting -> open -> done
        self.legs = {}                          # side -> dict(security_id, entry, stop, position_id, reentries)
        ctx.wake_at("09:20:00")

    def on_second(self, ctx: Context) -> None:
        if self.state == "done":
            return
        if self.state == "waiting":
            self._enter(ctx)
            return
        if ctx.time >= at("15:15:00"):
            ctx.exit_all(); self.state = "done"; return
        if ctx.mtm <= -600000:
            ctx.exit_all(); self.state = "done"; return
        for side, leg in self.legs.items():
            q = ctx.quote(leg["security_id"])
            if q.age != 0 or q.ltp is None:
                continue                         # the builder checks risk only on fresh frames
            if leg["position_id"] is not None and leg["stop"].breached_by(q.ltp):
                ctx.exit(leg["position_id"]); leg["position_id"] = None; leg["waiting_reentry"] = True
            elif leg.get("waiting_reentry") and leg["reentries"] < 1 and ctx.time <= at("14:30:00") \
                    and q.ltp <= leg["entry"]:
                ctx.sell(leg["security_id"], 1, Market()); leg["reentries"] += 1; leg["waiting_reentry"] = False

    def _enter(self, ctx: Context) -> None:
        if ctx.time < at("09:20:00"):
            return
        if ctx.time > at("09:30:00"):
            self.state = "done"; return
        chain = ctx.chain("NIFTY")
        if chain.age != 0:
            return                               # wait for a captured second, as the builder does
        i = chain.atm_index()
        if i is None or not (chain.ce.ltp_known[i] and chain.pe.ltp_known[i]):
            self.state = "done"; return          # on_unresolved_leg: skip_day
        for side, s in (("CE", chain.ce), ("PE", chain.pe)):
            sid = int(s.security_ids[i])
            self.legs[side] = {"security_id": sid, "entry": None, "stop": None,
                               "position_id": None, "reentries": 0}
            ctx.sell(sid, 1, Market())
        self.state = "open"

    def on_fill(self, ctx: Context, fill: Fill) -> None:
        for leg in self.legs.values():
            if leg["security_id"] == fill.security_id and fill.side == "sell":
                if leg["entry"] is None:
                    leg["entry"] = fill.price    # re_cost waits for the original entry price
                leg["position_id"] = fill.position_id
                leg["stop"] = pct_level(fill.price, ctx.params["sl_pct"], above=True)
```

The class is the build's first Python fixture, and the reference a user's first strategy is compared with.

# The dashboard's HTTP API: a plan

**Status: decided 2026-10-29 (STK-6: one origin served by axum; PRJ-6: backtesting runs while the market is open, the hold an admin switch, D8; ACC-5: sharing; the engine's ENG-5: background runs never stream frames, replays update at most three times a second; ENG-3: the data mode chosen per run; ENG-8: the admin's risk-free rate; ANA-6: results adjusted without a rerun; VAL-3: the hold-out); the routes and payloads are the planning agent's build choices, revised after the readiness reviews of 2026-10-29, and on 2026-10-30 for the operator's scope (PRJ-9): what can be backtested, `GET /api/v1/market/underlyings` (§8), and `422 not_backtestable` (§1, §4). Built so far: `GET /health` (A0, 2026-10-29); and in A6 (2026-10-31, the `product` track, [the build log](../build-log.md) A6) §2's session routes, §3's strategies and versions (but `copy`), §4's runs, results and adjustments (but `breakdown`, `compare` and `format=arrow`) and sharing, §8's `GET /api/v1/market/underlyings` and `GET /api/v1/market/status`, §9's user list and creation, risk-free rates, holidays and brokerage plans, and §10's job routes; and in B3 (2026-10-31, the `data` track, [the market data build log](../../market_data/build-log.md) B3) §8's catalogue over the matrices: the index futures, the `INDICES_FnO` spots, the stocks and their futures; and in B9 (2026-11-04, the `product` track, [the build log](../build-log.md) B9) §3's `copy`, §4's `DELETE /runs/{id}`, §9 in full, §11's limits, and §7's replay routes; and in B7 (to 2026-11-05, the `product` track with `engine`, `validation`, `analytics` and `metrics`, [the engine's build log](../../records/buildlog.json) B7) §4's `breakdown`, `compare` and `format=arrow`, §5 whole, §6, §7's strategy and chain, and §8's market routes. D10 (2026-11-23, the `replayplan` track, SIM-14) adds §7's optional `brokerage_plan_id` on a replay's strategy and `end`'s `unknown`. D15 (2026-11-23, the `removal` track) adds §6's `DELETE /analyses/{id}` and §3's `DELETE /strategies/{id}?results=true`. `ohlc`, `hybrid` and `source=candles` answer `422 unconfigured` until C1.** This is `ssp-app`'s API, under `/api/v1`, for the dashboard only. The market data API for other applications is `ssp-feed`'s, under `/api/feed/v1` ([feed-api-plan](../../market_data/next/feed-api-plan.md)). Authentication and isolation are [accounts-and-access](../../completed/accounts/accounts-and-access.md); the tables are [data-model](data-model.md).

## 1. Conventions

- **JSON** in and out (`application/json`), UTF-8, field names `snake_case`. Large result tables also offer `?format=arrow` (Arrow IPC stream, `application/vnd.apache.arrow.stream`); the dashboard reads JSON, so no page uses it yet. Its columns are the JSON rows' fields under the same names and values, a null wherever the JSON has one (an object such as `regime_labels` as its JSON text); what the JSON names beside its rows, `view` and `resolution`, is in the stream's schema metadata. An analysis table streams its Parquet columns as stored. Any other `format` is `400`.
- **Money** is integer paise in every payload (SIM-5), field names ending `_paise`; **prices** likewise. The dashboard formats rupees. **Times** are Unix ms (`*_ts`) and IST dates (`*_date`, `YYYY-MM-DD`). **Percentages** a person types are decimal strings (`"0.5"`) of at most seven decimal places, parsed exactly (never through a float) to parts per billion, the one internal unit for a percentage (1% = 10,000,000); a string with more places is `400 validation_failed`.
- **Ids** are UUID strings except `security_id` (an integer, SID-2).
- **Every route but `GET /health` and `POST /api/v1/auth/login`** needs a valid Access JWT and a session; every state-changing route also needs `X-SSP-CSRF` ([accounts-and-access](../../completed/accounts/accounts-and-access.md) §5). "Who" below is `user` (any signed-in account, on its own resources) or `admin`.
- **Not found and not yours look the same:** `404 not_found` ([accounts-and-access](../../completed/accounts/accounts-and-access.md) §3). Two exceptions widen what a read route answers, never a write route: a run shared with the user is readable by them (ACC-5), and the admin reads every user's strategies, runs and their results (ACC-5, read-only). List routes take `?owner_id=` from the admin only.

### The error envelope

```json
{ "error": { "code": "validation_failed", "message": "leg 2: strike rule needs an offset",
             "details": [ { "path": "legs[1].strike.offset", "problem": "required" } ] } }
```

`request_id`, a UUID v7, is added only on a `500`.

| Status | `code` values |
| --- | --- |
| 400 | `bad_request`, `validation_failed` (a malformed body or document) |
| 401 | `access_required`, `invalid_credentials`, `session_expired`, `account_disabled` |
| 403 | `csrf`, `password_change_required`, `forbidden` (a user on an admin route) |
| 404 | `not_found` |
| 409 | `conflict` (a name taken, a job already finished, a hold-out already spent, a hold-out over work not ended, §5), `limit_reached` (§7, §11), `market_open` (opening a replay with a strategy, or `play`, `seek` or `step` on one, while the session is open and the admin's hold is on, PRJ-6; `details` carries `closes_ts`), `holdout_locked` (a run, sweep or walk-forward whose range touches the strategy's locked, unspent hold-out, VAL-3; `details` carries its dates) |
| 413 | `too_large` (a span or a sweep over a route's limit) |
| 422 | `unconfigured` (e.g. OHLC mode before tickvault writes candles, BAR-4; the store with no budget; a margin with no SPAN folder); `validation_failed` for a well-formed run or sweep the strategy cannot run as asked, with `details[].problem` one of `E_SERIES_FOR_MODE` (the document uses a series the data mode lacks) or `E_BAR_TIMEFRAME` (`bar_timeframe` missing for `ohlc` or `hybrid`, or given for `per_second`); `not_backtestable` for a run, sweep, walk-forward or hold-out spend whose underlying the catalogue cannot back over its range (PRJ-9, §8), `details` being the catalogue's reasons for the instruments the strategy trades, each `{"code","instrument","message",…}` as §8 lists them |
| 429 | `rate_limited`, with `Retry-After` |
| 500 | `internal` (the message never carries internals; the `request_id` finds the log line) |

### Pagination

List routes take `limit` (default 50, maximum 500) and `cursor` (opaque, from the last response) and answer:

```json
{ "items": [ … ], "next_cursor": "eyJ0…" | null, "total": 1234 }
```

`total` is exact for lists under 10,000 rows and `null` above. Lists answer oldest first, but `analyses`, which answers newest first; only `trades` takes an `order`, so the dashboard walks `runs`, `jobs` and `shared` to the end and reverses them.

## 2. Health and the session

| Method and path | Who | Request | Response |
| --- | --- | --- | --- |
| `GET /health` | anyone (loopback only through nginx; behind Access from outside) | | `{"status":"ok"|"unconfigured","version":"…","db":"ok"|"unreachable"|"unconfigured","archive_days":502,"store_days":40}` (`archive_days`, the index chains' dates, null until the catalogue is read; `store_days` null with no `SSP_CACHE_DIR`); `db` is a `SELECT 1` bounded by 2 s |
| `GET /api/v1/auth/identity` | anyone past Access (no session needed) | | `{"access_email"}`: the Google email the request came with, for the login page |
| `POST /api/v1/auth/login` | anyone past Access | `{"username","password"}` | `200 {"user":{…},"csrf_token":"…"}` and the `ssp_session` cookie; errors per [accounts-and-access](../../completed/accounts/accounts-and-access.md) §2 |
| `POST /api/v1/auth/logout` | user | | `204` |
| `GET /api/v1/auth/me` | user | | `{"user":{"id","username","role","must_change_password"},"csrf_token","access_email","session_expires_ts","reminders":[{"kind":"risk_free_rate_stale","last_entered_ts"}]}`; reminders are the admin's only (ENG-8) |
| `POST /api/v1/auth/change-password` | user | `{"current_password","new_password"}` | `204`; revokes the user's other sessions |

## 3. Strategies

Every strategy is a builder document (ENG-2).

| Method and path | Request | Response |
| --- | --- | --- |
| `GET /api/v1/strategies` | `?archived=false&limit&cursor` (admin: `&owner_id`) | page of `{"id","name","latest_version","updated_ts","runs":12,"underlyings":["NIFTY"],"copied_from":{"strategy_id","version","owner_username"}|null}`; `underlyings` names what its versions trade, in order (D16) |
| `POST /api/v1/strategies` | `{"name","description","spec":{…}}` | `201 {"id","version":1}`; the first version is validated and saved |
| `GET /api/v1/strategies/{id}` | | `{"id","name","description","latest_version","versions":[{"version","created_ts","underlying":"NIFTY"}],"copied_from","owner_username"}`: `owner_username` names the strategy's owner to whoever may read it, the owner or the admin, as `copied_from` names the source's |
| `PATCH /api/v1/strategies/{id}` | `{"name"?, "description"?, "archived"?}` | the strategy; never changes a version |
| `DELETE /api/v1/strategies/{id}` | `?results=false` (default false; anything but `true` or `false` is `400`) | `204`, the owner only (`404` for anyone else). Without `results`, only when no run, sweep, trial or hold-out cites it (`409 conflict` otherwise: archive it instead). **With `results=true`**, in one transaction: every sweep and every run of it (not trials, which go with their sweep) is checked and removed by the rules of its own `DELETE` (§4, §5), trial series kept (VAL-1) and comparisons gone; then the strategy is deleted when nothing cites it any more, and hidden otherwise ([data-model](data-model.md) §2, `removed_at`), its trials, family counts and hold-outs staying. If any of them stays, nothing is removed: `409 conflict`, whose `message` names the first with its reason and whose `details` lists each as `{"kind":"sweep"|"run","id","name","problem"}`, sweeps first, each kind oldest first. **A hidden strategy is found by no route**, for its owner or the admin: not listed, its name free again, and `404` by id, for its versions and hold-out, for a change, a version, a copy or a removal, and for a run, sweep, walk-forward, replay or hold-out on it; the audit log names it as it names a deleted one, not at all; a copy given before stays its receiver's, with `copied_from.owner_username` as it was |
| `POST /api/v1/strategies/{id}/versions` | `{"spec"}` | `201 {"version":n}`; a new immutable version (SPEC-3) |
| `GET /api/v1/strategies/{id}/versions/{version}` | | `{"version","spec","schema_version","created_ts"}` |
| `POST /api/v1/strategies/{id}/copy` | `{"grantee_username","version"?}` (the latest when absent) | `201 {"strategy_id","version":1}`: a new strategy owned by the grantee (ACC-5); the owner only; `404` when no active account has that username |
| `POST /api/v1/strategies/validate` | `{"spec"}` | `200 {"valid":true,"warnings":[…],"resolved":{…}}` or `400 validation_failed` with paths, checked against [strategy-spec](../../engine/next/strategy-spec.md), its underlying against the catalogue of §8 (`E_UNDERLYING`, `W_NOT_BACKTESTABLE` with the catalogue's reasons) |
| `GET /api/v1/strategies/schema` | | the builder's JSON Schema, which the builder form is generated from |

## 4. Runs and their results

**Create** — `POST /api/v1/runs`:

```json
{ "strategy_id": "…", "strategy_version": 3, "name": "straddle Oct",
  "date_from": "2026-08-01", "date_to": "2026-10-28",
  "data_mode": "per_second", "bar_timeframe": null,
  "fill_model": "next_touch", "fill_delay_seconds": 1,
  "capital_paise": 50000000,
  "benchmark_sharpe": 1.5,
  "brokerage_plan_id": null,
  "include_untrusted_days": false }
```

`data_mode` is `per_second`, `ohlc` or `hybrid` (ENG-3, ENG-4): **it belongs to the run, never to the strategy**, and the run is checked against the series the document uses (`422 validation_failed` with `E_SERIES_FOR_MODE` or `E_BAR_TIMEFRAME`). `bar_timeframe` (`1m`, `3m`, `5m`, `10m`, `15m`, `30m`, `60m`, `1d`) is required for `ohlc` and `hybrid` and absent for `per_second`; `ohlc` and `hybrid` answer `422 unconfigured` until tickvault writes candles (BAR-4). `fill_model` is `next_touch` (SIM-1), `same_touch`, `ltp` or `next_bar_open` (OHLC mode), as [simulator](../../engine/next/simulator.md) §4 defines them. **`fill_delay_seconds`** (SIM-12) may be left out or null: it is the whole number of seconds, 0 or more, after the decision at whose touch every order fills, `next_touch`'s 1 and `same_touch`'s 0 when it is not given; with it given beside either, the run is stored as `same_touch` with 0 and as `next_touch` with any other delay, so the previous release reads every run; beside `ltp` or `next_bar_open` only 0 is taken, and anything else, or a delay that is not whole seconds from 0, answers `400 validation_failed` at `fill_delay_seconds`. `capital_paise` may be null (ANA-7: P&L-only metrics then). `benchmark_sharpe` may be null or left out: it is the annual Sharpe ratio, on `sharpe`'s basis, that `psr_benchmark` measures the run against, any number, with no default, and it stays as set ([analytics-plan](../../engine/next/analytics-plan.md) §5). `brokerage_plan_id` names an admin plan, or null, in which case net P&L is labelled "excl. brokerage". `include_untrusted_days` (default false) is the only way to run over schema-1 index days, whose strike axis may be wrong (row 28). **A `dte` filter on an equity-only strategy** (SPEC-6) answers `422 validation_failed` with `W_DTE_NO_EXPIRY` at `/filters/dte` until the caller sends `"accepted_warnings":["W_DTE_NO_EXPIRY"]`: the run then goes without the filter, its base view labelled and its events saying so. A range touching the strategy's locked hold-out answers `409 holdout_locked` (VAL-3). **A range the catalogue cannot back** (§8: the underlying unclassified, no day or no trusted day of an instrument the legs trade, a lot size, charge rate or session missing) answers `422 not_backtestable` with the reasons, and no job is made (PRJ-9, rule 7). **The day filters and the slippage percentage are not run fields:** they are the strategy version's own `filters` and `slippage.pct_of_premium`, the run's **base view** (ANA-6, SIM-3), applied after the test for an intraday strategy and changed on the result as adjustments without running it again; a BTST or positional strategy runs its `filters` inside the test, so changing them there means a new version and a new run. An `analysis` job follows the run automatically (PY-2). Response `202 {"run_id","job_id","position_in_queue":0,"starts_after_ts":null}`; while the market is open and the admin's hold is on, `starts_after_ts` is the close in force (PRJ-6).

| Method and path | Request | Response |
| --- | --- | --- |
| `GET /api/v1/runs` | `?strategy_id&status&limit&cursor` (admin: `&owner_id`) | page of `{"id","name","strategy":{…},"date_from","date_to","status","days_done","days_total","metrics":{headline}}` |
| `GET /api/v1/runs/{id}` | | the run's configuration, with `fill_delay_seconds` (a run stored before SIM-12 reads as its model's own: 1 under `next_touch`, 0 otherwise) and `benchmark_sharpe` (null without one), its base view (the version's `filters` and slippage percentage), status, `current_adjustment_id`, the base view's `metrics` summary, `cost_rows_unverified`, `rate_table_as_of_ts`, its analyses by adjustment, its job as `GET /api/v1/jobs` shows it, whose `progress.left_out` gives the days the run left out and why once it is done, and `progress.charge_rows` and `progress.brokerage_rows` the rows it was charged with, as they were then, which its adjustments charge again, and `progress.lot_size_rows` the lot-size rows its fills were sized by, as they were then (`id`, `underlying`, `instrument_kind`, `lot_size`, `first_expiry`, `verified`), whose unverified ones the results page names (SIM-4), `holdout_spent`, `family_trials_before` (null but on a spent hold-out's run: the rows of the strategy's trial ledger older than the run, over every range, VAL-3), `owner` (`{"username"}`, the owner's, to the owner, a grantee and the admin alike, as `GET /api/v1/shared` names it), and `shared_by` (the owner's username when it is shared with the caller); no links, since each result is the run's own path below |
| `POST /api/v1/runs/{id}/cancel` | | `202 {"run_id","cancelled"}`: `true` when a queued run, or one a runner has claimed but not started, is cancelled at once, `false` when a running one is asked to stop, and a running job asked to stop ends `cancelled`, never queued again ([data-model](data-model.md) §2, the claim); `409` if already finished |
| `DELETE /api/v1/runs/{id}` | | `204`; `409` while the run is queued or running or an analysis or a `market_read` of it runs (a queued one is cancelled), if it is its strategy's hold-out spend, or if another user's comparison cites it (it goes when they delete their own run); `404` for anyone but the owner, and for a sweep's trial; its shares, adjustments and analyses, its owner's comparisons of it among them, go with it, even when shared, and its trials stay counted (VAL-1) |
| `GET /api/v1/runs/{id}/metrics` | `?adjustment` | `metrics.json` whole, keyed as [analytics-plan](../../engine/next/analytics-plan.md) §2's metric table (which also marks the headline set and the keys a sweep may optimise): each metric with its value, unit, sample size and interval where one exists. A file is served as it was kept, so a run from before `psr_benchmark` has no such key. Beside it, `unknown` (D7): `{"causes":[{"part","fills"?,"trades","days","first_day","last_day","follows"?,"no_plan_row"?:[{"plan","instrument_kind","from"}],"engine"?:[code]}],"metrics":{key:[cause index]}}`, worked out on each read by `ssp-core::metrics::unknowns` from the run's fills, the view's trades and days, the events' unknown codes and the run's plan with its rows as they stand, so a run kept before D7 has it too. A part is a charge component, `exit_price`, `gross_pnl` or `measured_slippage`; `follows` names the part it rides on (GST on brokerage); `from` is the plan's first row for the kind, null when it has none; `engine` holds the engine's codes (`run_ended_without_exit`, `no_expiry_session`, `no_session_price`, `missing_session`, `no_settlement_spot`, `unfilled_at_close`). A metric is listed when it reads unknown and a cause reaches it `{headline}` in the routes below is that table's headline set |
| `GET /api/v1/runs/{id}/trades` | `?adjustment` + filters below | page of trade rows ([data-model](data-model.md) §3 `trades.parquet`), with `pct_slippage` under an adjustment; each row's `unknown` lists the parts it lacks (a charge component, `exit_price`, `measured_slippage`), and the page's `unknown`, `{"parts","trades"}`, the parts its filtered trades lack and how many trades lack a net |
| `GET /api/v1/runs/{id}/fills` | `?adjustment&trade_id&limit&cursor` | page of fill rows |
| `GET /api/v1/runs/{id}/daily` | `?adjustment&format=json|arrow` + the day filters | every day of the run, with `kept` under an adjustment; each row's `unknown` lists the parts it lacks (a charge component, `gross_pnl`, `measured_slippage`), in the Arrow stream as the array's text |
| `GET /api/v1/runs/{id}/equity` | `?adjustment&format=json|arrow&date` | the view's curve (D14): the days it keeps, `equity_paise` net of charges and null from the first kept day whose net P&L is unknown on, a day's last point its net exactly. The base view's is `"resolution":"downsampled"` (`ts`, `date`, `equity_paise`, and `realised_paise`, `unrealised_paise`, `open_positions` as executed), each fill's charges off from its own second on; one with a slippage percentage, and every adjustment, is `"resolution":"day"` (`date`, `equity_paise`), since the percentage moves the prices the seconds were marked at. With `date`, one day's points as executed, gross |
| `GET /api/v1/runs/{id}/events` | `?date&kind&limit&cursor` | page of events |
| `GET /api/v1/runs/{id}/breakdown` | `?adjustment&by=dte|weekday|month|hour|exit_reason|leg|vix_band` + filters | `{"by","rows":[{"key","trades","win_rate","net_pnl_paise","avg_win_paise","avg_loss_paise","max_profit_paise","max_loss_paise","unknown"}]}`, `unknown` the parts the bucket's trades lack |
| `GET /api/v1/runs/{id}/slippage` | `?adjustment` | `{"view","slippage"}`: the slippage the view's fills met (SIM-2, SIM-12), from `ssp-core::metrics::slippage`, over the fills of the days the view keeps, settlements out. Metrics (`{value,n,unit}`): `total` (paise, n fills; unknown if a fill has no seen price), `per_trade` and `per_fill` (averages of the known), `entries`, `exits`, `share_of_premium` (ratio of the premium traded), and beside them what the view's slippage percentage takes, `percentage`, `percentage_entries`, `percentage_exits` (null when unset, n the fills in its scope). `split` (SIM-13) gives each of `total`, `per_trade`, `per_fill`, `entries` and `exits` as `{spread, delay}`, two metrics that add up to it: the spread, the decision second's touch against the seen price, and the delay, the fill against that touch (simulator §5); a sum is unknown when a fill's part is, and an average is over the known parts, n saying how many. Rows: `by_leg` (`leg`, `side` the order's: a buy that closes a short is `buy`) and `by_hour` (IST hour of the fill), each `{fills, slippage_paise, spread_paise, delay_paise, premium_paise, share_of_premium, percentage_paise}`; `distribution` (`n`, `min_paise`, `p25_paise`, `median_paise`, `p75_paise`, `p95_paise`, `max_paise`, ten equal `bins` `{from_paise,to_paise,fills}`); `worst`, the ten fills that cost most (`fill_id`, `trade_id`, `date`, `ts`, `leg`, `side`, `opens`, `security_id`, `quantity`, `fill_price_paise`, `decision_ltp_paise` (the seen price), `decision_touch_paise` (the decision second's ask for a buy, its bid for a sale), `slippage_paise`, `spread_paise`, `delay_paise`, `share_of_premium`, and `instrument`, named from its trade: `{kind: OPT|FUT|EQ, underlying, expiry, strike_paise, option_type}`, null for a fill no kept trade holds); `fill_delays` (`{seconds, fills}`, the seconds from each fill's decision to its fill: the run's `fill_delay_seconds` and any wait beyond it); `unknown_fills`; `unknown_trades` (the trades `per_trade` leaves out, each with a fill that has no seen price); `labels` (`slippage % not set`, `N fills with no seen price`, `N fills with no touch at their decision second, so their spread and delay are unknown`, `N trades with no seen price, left out of the per-trade average`) |
| `POST /api/v1/runs/compare` | `{"run_ids":[…≤ 6],"adjustments"?:{run_id: adjustment_id}}` | the headline metrics side by side, each run with its `unknown` as the metrics route gives it, their daily series aligned by date, and the days each view filters out (`filtered`), through which its equity runs flat |

**`?adjustment`** is an adjustment's id, or `base` for the base view; absent, the run's `current_adjustment_id`, or the base view when it has none. Every response names the view it was computed under.

**Trade and day filters** (on `trades`, `daily`, `breakdown`): `dte` (a list, e.g. `dte=0,1,2`; calendar days, ENG-9; DTE 0–6 as the operator asked, any integer accepted), `weekday` (`mon`…`fri`), `month` (`2026-09`), `date_from`, `date_to`, `side`, `leg`, `exit_reason`, `result=win|loss`, `sort=entry_ts|net_pnl|mae|mfe`, `order=asc|desc`. These are views for reading, not trials: a filtered result says how many trades the filter kept, and its metrics are recomputed on the filtered set, never mixed with the unfiltered. To keep a setting as the run's result, apply it as an adjustment.

### Adjustments (ANA-6)

| Method and path | Who | Request | Response |
| --- | --- | --- | --- |
| `POST /api/v1/runs/{id}/adjustments` | the owner | `{"settings":{…}}`, the shape of [data-model](data-model.md) §2 and the simulator's §10 (the spec's `filters`, whose `vix` takes an optional `origin` index, plus `slippage_pct_ppb` and `slippage_scope`; `slippage_pct` may be sent as a decimal string in place of `slippage_pct_ppb`) | `201 {"adjustment_id","settings","metrics":{headline},"trial_recorded":true,"analysis_id","analysis_starts_after_ts"}`, computed in the request; settings the run already has answer `200` with that row and `"trial_recorded":false`. Either way it becomes the run's current adjustment. `400 validation_failed` for day keys on a BTST or positional strategy |
| `GET /api/v1/runs/{id}/adjustments` | owner, grantee, admin | | `{"current_adjustment_id","items":[{"adjustment_id","settings","created_ts","created_by","metrics":{headline},"analysis_status"}]}` |

Each new adjustment counts as a trial of the strategy's family (VAL-1), and the response's headline metrics carry the family's new trial count, so the user sees what the search cost. A grantee or the admin may read adjustments but not apply them.

### Sharing (ACC-5)

| Method and path | Who | Request | Response |
| --- | --- | --- | --- |
| `POST /api/v1/runs/{id}/shares` | the owner | `{"grantee_username"}` | `201 {"grantee":{"id","username"},"created_ts"}`; `404` when no active account has that username; sharing again is `200` |
| `GET /api/v1/runs/{id}/shares` | the owner | | `{"items":[{"grantee":{"id","username"},"created_ts"}]}` |
| `DELETE /api/v1/runs/{id}/shares/{user_id}` | the owner | | `204` |
| `GET /api/v1/shared` | user | `?limit&cursor` | page of runs shared with the caller: `{"run_id","name","owner":{"username"},"strategy_name","shared_ts","metrics":{headline}}` |

A shared run is read whole (its results, adjustments and analyses) and changed by nobody but its owner. The grantee cannot see the strategy's document unless they were also given a copy.

## 5. Sweeps and walk-forward

| Method and path | Request | Response |
| --- | --- | --- |
| `POST /api/v1/sweeps` | `{"strategy_id","strategy_version","kind":"grid"|"random","samples"?:200,"seed"?:"12345","objective":"<metric key>", …the run fields of §4}` | `202 {"sweep_id","trials_total","job_id","starts_after_ts"}`. **A sweep varies only the strategy's declared `parameters`** ([strategy-spec](../../engine/next/strategy-spec.md) §2), each over the values its declaration lists; nothing else is swept and no document path is accepted. `grid` runs their Cartesian product; `random` draws `samples` combinations uniformly from the declared values, with `seed` (a decimal string of an unsigned 64-bit integer; derived from the sweep's id when absent, and stored either way). `objective` is a key [analytics-plan](../../engine/next/analytics-plan.md) §2 marks as an objective. The day filters and the slippage percentage are never parameters of an intraday strategy: apply adjustments to its trial runs instead |
| `POST /api/v1/sweeps/walk-forward` | `{…as above, "split":{"in_sample_days":60,"out_of_sample_days":20,"anchored":false,"step_days":20},"cpcv_groups"?:10}` | `202`; `kind` is the inner search (`grid` or `random`); `cpcv_groups` is the number of groups S for combinatorially purged cross-validation ([analytics-plan](../../engine/next/analytics-plan.md) §4), an even number no larger than the days or 20, since S = 22 is already 705,432 combinations; none when absent; each window's in-sample best is run out of sample, every trial recorded (VAL-1); the sweep's `split` adds `embargo_sessions`, the longest hold any trial's strategy type allows, which separates each in-sample from its out-of-sample ([analytics-plan](../../engine/next/analytics-plan.md) §4), so a range too short to hold it answers `422 validation_failed` with `E_SWEEP`. A trade spanning an in-sample's end, or still open at a tested window's end, is purged with everything entered from its decision on (VAL-7, VAL-8, [analytics-plan](../../engine/next/analytics-plan.md) §4) |
| `GET /api/v1/sweeps` / `{id}` | | the sweep, its owner (`"owner":{"username"}`, as a run's, so an admin reading another user's sweep sees whose it is: UI-5), its status, the best trial by objective, `trials_total` and the strategy's lifetime trial count; `GET …/{id}` alone adds `validation`, the sweep's `validation.json` without `ssp_schema` ([data-model](data-model.md) §3, below), null until the sweep ends and for a sweep that ended before the file existed |
| `GET /api/v1/sweeps/{id}/trials` | `?sort&limit&cursor` | page of `{"trial_index","parameters","metrics","run_id","is_oos","window"}`; each trial is a run (`kind: "trial"`), so the routes of §4 read it, adjustments included, but for `equity` and `events`, which answer `404` since a trial has neither file; a walk-forward trial's `metrics` hold `trades_dropped` ([analytics-plan](../../engine/next/analytics-plan.md) §2) |
| `GET /api/v1/sweeps/{id}/surface` | `?x=<param>&y=<param>&metric=` | the values for a heatmap; other parameters fixed at the best trial's, which the response names |
| `POST /api/v1/sweeps/{id}/cancel`, `DELETE /api/v1/sweeps/{id}` | | as for runs: a delete answers `409` until the sweep has ended, while an analysis or a `market_read` of it or of any trial runs (a queued one is cancelled), or if a trial is its strategy's hold-out spend; its analyses and its trials', comparisons among them, go with it, and deleting keeps the trial count (data-model §2) |

**`validation`** is analytics-plan §5's R-sweep figures, read by whoever may read the sweep: `{"sharpe_basis","objective","scopes":[…]}`, one scope for a sweep (`window` null) and one per walk-forward window, over that window's in-sample trials. A scope holds `window`, `carries_positions` (true for a BTST or positional strategy, whose CSCV figures are unpurged, VAL-9; a file from before the key has none, which claims nothing either way), `trials_total`, `trials_left_out`, `family_trials` and `family_left_out` (N, from `family_trial_counts`, or the series the ledger lists if there are more), `flat_trials` (the family's trials that never traded, VAL-5), `sessions`, `sessions_left_out`, `sessions_per_year` and `best` (`{"trial_index","objective_value"}` or null), then each figure as `{"trials_total","trials_left_out","value","unknown"}`: `value` null with `unknown` naming why, `trial_left_out`, `objective_unknown`, `constant_series`, `too_few_sessions`, `too_few_trials`, `too_many_splits`, `groups_not_even`, `groups_above_sessions`, `ragged_series`, `no_p_value`, `no_sharpe_error`, `sharpe_not_positive`, `no_in_sample_spread`, `off_the_grid`, `no_neighbours` or `carries_positions`. Over the family: `adjusted_p_values` (a list, `{"trial_index","t","p_value","holm","benjamini_hochberg","benjamini_yekutieli"}`), `deflated_sharpe` (`probability`, `threshold`, `sharpe`, `benchmark`, `trials`, `effective_trials`, `average_correlation` (null when fewer than two trials vary), `sharpe_variance`, `skew` and `kurtosis` (null when the best trial never traded)), `backtest_length` (`years`, `years_available`, `annual_sharpe`, `effective_trials`) and `haircut` (`t`, `p_value`, `bonferroni`, `holm`, `bhy`, each `{"p_value","sharpe","haircut"}`). Over the sweep's own trials: `t_hurdle` (`t`, `hurdle`), `pbo` (`pbo`, `threshold`, `groups`, `combinations`), `degradation` (`slope`, `intercept`, `in_sample_mean`, `out_of_sample_mean`), `out_of_sample_loss` (a number), `cpcv_paths` (`paths`, `groups`, `median`, `spread`, the sample standard deviation of the path Sharpe ratios, null for one path, and `below_zero`, the share below 0) and `plateau` (`value`, `neighbours`, `possible`, `median`, `median_ratio`, `positive_share`, `worst`). `sharpe`, `benchmark`, a haircut's `sharpe` and `cpcv_paths`' Sharpe ratios are at the data's frequency; `annual_sharpe` is annualised.

A sweep's size is capped (`trials_total` ≤ `max_trials_per_sweep`, a target of 5,000, [data-model](data-model.md) §4) and answers `413 too_large` above. A sweep stopped at the market's open, with the admin's hold on, resumes after the close without running a finished trial again (PRJ-6).

### The hold-out (VAL-3)

| Method and path | Who | Request | Response |
| --- | --- | --- | --- |
| `POST /api/v1/strategies/{id}/holdout` | the owner | `{"from_date","to_date"}` (the most recent part of the archive the owner chooses) | `201 {"holdout_id","from_date","to_date","locked_ts","spent_ts","spent_run_id"}`; `409 conflict` when one is already locked and unspent, or a run or sweep of the strategy over those dates has not ended |
| `GET /api/v1/strategies/{id}/holdout` | owner, admin | | the latest hold-out, locked or spent, as above, or `404` |
| `POST /api/v1/holdouts/{id}/spend` | the owner | the run fields of §4, without dates | `202 {"run_id","job_id"}`: the one run over the hold-out (`holdout_spent: true`); a second spend is `409 conflict` |

While a hold-out is locked and unspent, every run, sweep and walk-forward of that strategy whose range touches it answers `409 holdout_locked`, and no analysis reads its days. A hold-out cannot be unlocked unspent.

## 6. Analyses

Every run, sweep, walk-forward and new adjustment gets an analysis automatically (PY-2): its id is in the run's or the adjustment's response, and its outputs are read through the routes below. A user may also ask for one: a comparison of runs, or another kind, parameters or seed.

| Method and path | Request | Response |
| --- | --- | --- |
| `POST /api/v1/analyses` | `{"subject_kind":"run"|"sweep"|"compare","subject_ids":[…],"adjustment_id"?:"…","kind":"validation"|"monte_carlo"|"regimes"|"attribution"|"smile"|"margin"|"full","parameters":{…},"seed"?:"123"}` | `202 {"analysis_id","job_id","starts_after_ts"}`; `parameters` are those [analytics-plan](../../engine/next/analytics-plan.md) §5 names for the kind (CPCV's group counts among them); `seed` is a decimal string of an unsigned 64-bit integer, derived from the subject's id as [analytics-worker](../../engine/completed/analytics/analytics-worker.md) §4 says when absent, and stored either way (VAL-1). It is an `analysis` job like the automatic ones, but for `attribution`, `smile` and `margin`, each of which queues a `market_read` job first and the `analysis` job when that is done ([analytics-plan](../../engine/next/analytics-plan.md) §7, [span-margin-plan](../../engine/next/span-margin-plan.md) §7), its `job_id` the first's. `margin` reads NSE's stored SPAN and exposure margin files and no market day; with no SPAN folder configured (`SSP_SPAN_DIR`) it answers `422 unconfigured`, after the run was found to be the caller's, and no row is made. **A run** takes one finished run of the caller's and any kind. **A sweep** takes one finished sweep or walk-forward of the caller's (`404` otherwise, `409 conflict` until it is done or while its folder is being analysed), no `adjustment_id`, and `kind` `full` or `validation`. **A comparison** takes two different finished runs of the caller's, the first compared with the second, each under its base view, with no `adjustment_id` and `kind` `full` or `validation`: `compared_sharpe.difference`, the Ledoit–Wolf test of their Sharpe ratios on the days they share, read by whoever may read both runs |
| `GET /api/v1/analyses` | `?limit&cursor` | the analyses the caller may read, newest first by when each was asked for (§1's pagination, `total` over the same set): the caller's own, automatic ones among them, and those whose every subject is a run shared with the caller (§4's sharing, as `GET /api/v1/shared` scopes it), so a grantee sees a shared run's analyses and a comparison only when both its runs are shared with them; never another user's otherwise, the admin's included, and never a sweep's but its owner's. Each item: `id`, `kind`, `status`, `subject_kind`, `subjects` (`[{"id","name"}]` in `subject_ids` order: a run's name, a sweep's run-fields name or else its strategy's name and version, null for a subject since removed), `adjustment_id` (null for the base view), `owner` (`{"username"}`), `created_ts` and `finished_ts` (null until it ends) |
| `GET /api/v1/analyses/{id}` | | status (`queued` with `starts_after_ts` during the session while the hold is on), `summary`, the list of figures and tables |
| `DELETE /api/v1/analyses/{id}` | | `204`, the owner only (`404` for anyone else, the admin and a grantee included, and for an unknown id); `409 conflict` while a job of it, `analysis` or `market_read`, is claimed or running; a queued one is cancelled (`last_reason` `analysis_deleted`). The row goes, an adjustment it analysed reads without one (`analysis_status` and, when the settings are applied again, `analysis_id` are null), and only its own outputs go: in its view's folder everything beside `view/` when `manifest.json`, or `job.json` where it stopped before one, names this analysis, and nothing when it names another or another analysis of that folder is claimed or running, which replaces it all; the whole folder for a comparison, and for an `attribution`, a `smile` or a `margin` no other analysis shares. A kind a later release added, met after a rollback, lists, reads and goes as a suite's does. `results_bytes` follows the files: what is left is counted by the analysis that wrote it, what went by none |
| `GET /api/v1/analyses/{id}/report` | | `report.json`: each number with its sample size and interval (ANA-2) |
| `GET /api/v1/analyses/{id}/figures/{name}` | | a Plotly figure specification, drawn as is by the dashboard (ANA-3) |
| `GET /api/v1/analyses/{id}/tables/{name}` | `?format=json|arrow` | a table |

What each `kind` computes is [analytics-plan](../../engine/next/analytics-plan.md).

## 7. Replays

A replay is one day, watched, with an optional strategy attached (ENG-5). The session lives in `ssp-app`'s memory; one per user (`SSP_MAX_REPLAYS_PER_USER`). **While the market is open and the admin's hold is on, a strategy cannot be attached** (PRJ-6; with the hold off, D8's default, a strategy attaches and plays through the session): `POST /replays` with a `strategy` answers `409 market_open`, a replay with a strategy that is playing at the open stops with an `error` event of that code, and `play`, `seek` and `step` on one answer `409 market_open` until the close, while `pause` and `speed` still work. A replay without a strategy is always available; during the session a day not yet stored is read straight from the archive. A replay's `underlying` is an index with an option chain or, from D19, an F&O stock, told apart by the archive: a name with an `INDICES/<name>` folder is an index, any other a stock (D22: a stock spelled in capitals alone, RELIANCE, was taken for an index): a stock's day is its row of that day's `STOCKS` file (from the store, else the archive), watched without a strategy, since strategies replay on an index; its clock is the file's seconds and its state's `spot_paise` the stock's last price, `vix_x100` null.

| Method and path | Request | Response |
| --- | --- | --- |
| `POST /api/v1/replays` | `{"date","underlying":"NIFTY","strategy"?:{"strategy_id","strategy_version","fill_model","fill_delay_seconds"?,"capital_paise","brokerage_plan_id"?}}` | `201 {"replay_id","grid":{"first_ts","last_ts","seconds":23140,"gaps":[[from,to],…]},"chain":{"expiry","strikes":[paise…]}}`, every strike the day's axis held in order (D17); an index's chain day, or for a stock `"chain": null`; `400` on `strategy` for a stock, `404` for a day or a name the archive lacks; opening past `max_replays_per_user` closes the user's oldest session first and says so in `closed_replay_id`, and past the six replays the app's memory sets aside for all users, two each for three (`config::resources`, [architecture](architecture.md) §6) it answers `409 limit_reached`; a line for another security comes from `GET /market/series`; a strategy with expressions warms as a run's first day does, from the days before ([simulator](../../engine/next/simulator.md) §7), and one whose legs or expressions read a future or a stock answers `422 unconfigured`; a version that trades another underlying than the day's answers `400` on `strategy_version`, naming both (D16); **a replay gives the fills and figures of a one-day run of that day with the same brokerage plan** (SIM-14): without `brokerage_plan_id` it charges no brokerage and its summary says "excl. brokerage", as before; with one, brokerage and GST come from the plan's rows by a run's costs code, a plan with no row in force for the day or for a kind traded makes them unknown, and `end` names the cause (D7); a plan that does not exist answers `400` on `brokerage_plan_id`; nothing of a replay is stored. Three things differ because it has no range of its own: `realised_vol` annualises by that one day where a longer run annualises by its range, a breakout's earlier days are read as a run through them would have read them, and there is no `include_untrusted_days`, so neither the day nor its warm-up reads an untrusted day (SRC-7), as a run's default; the version's slippage percentage is shown as its own P&L line and moves no decision (SIM-3) |
| `POST /api/v1/replays/{id}/control` | `{"action":"play"|"pause"|"seek"|"speed"|"step","ts"?, "speed"?: 1|2|5|10|30|60, "seconds"?: 1}` | `200 {"state"}`; `seek` to any second of the day, `step` while paused, 1 to 3,600 seconds; `409 market_open` as above |
| `GET /api/v1/replays/{id}` | | the current state (as the `state` event), never empty: it, the chain and the stream's first event wait for the replay's first one; when the replay ends without one, the read and the chain answer `404` and the stream closes |
| `GET /api/v1/replays/{id}/chain` | `?ts` | the option chain of that second's frame (as §8), for the chain panel when paused; a frame is stamped after its second starts, so the second is read to its end (D17: it answered the second before); `400` on a stock's day, which has none |
| `GET /api/v1/replays/{id}/series` | `?of=spot|vix|ce|pe|straddle|atm_straddle&strike_paise` (the strike for `ce`, `pe` and `straddle`) | a chart's line over the whole day, from the day the replay holds (D17): `{"from_ts","after":[seconds…],"value":[…]}`, one value a captured second, paise (VIX × 100), null where it is not known; a straddle is its CE and PE last prices together, null when either is; `atm_straddle` follows the strike nearest the spot on each frame's own axis (a tie takes the lower) and adds `strike`. `400` on `of` or `strike_paise`; a stock's day serves `spot` only, from its `STOCKS` row. The page draws none of it past the replay's second |
| `DELETE /api/v1/replays/{id}` | | `204`; also closed after 30 min idle |
| `GET /api/v1/replays/{id}/stream` | | **server-sent events**, below |

**The stream** sends **at most three `state` events a second** whatever the speed: at 60x the server advances sixty seconds of the day per wall second and sends the state as it stands at each send, never every second it passed. Its events:

| Event | When | `data` |
| --- | --- | --- |
| `state` | ≤ 3 per second while playing, and once after every control | `{"ts","speed","playing","spot_paise","vix_x100","chart_points":[{"ts","price_paise"}…since the last state],"positions":[{"leg","security_id","qty","avg_paise","ltp_paise","pnl_paise"}],"closed":[{"leg","security_id","qty","entry_ts","entry_paise","exit_ts","exit_paise","reason","pnl_paise"}],"pnl":{"realised_paise","unrealised_paise","charges_paise","slippage_paise","slippage_pct_paise"},"chain_version":n}`; `slippage_paise` is the slippage measured, and `slippage_pct_paise` the version's percentage over the day's fills so far, its own line and in no other (SIM-3), null when the version sets none |
| `fill` | each fill, batched into the next `state` send | `{"ts","leg","security_id","side","qty","price_paise","reason"}` |
| `event` | strategy decisions worth showing (an entry armed, a filter skip, a re-entry) | `{"ts","kind","leg","security_id","detail"}` |
| `gap` | the clock crosses seconds with no frame | `{"from_ts","to_ts"}` |
| `end` | the day's last second | `{"summary":{…the day's metrics},"unknown":{"causes","metrics"}}`; `unknown` names what each unknown figure lacks, as `GET /runs/{id}/metrics`'s does (D7); `{"summary":null}` with no strategy attached |
| `error` | the strategy or the reader failed, or the market opened with a strategy attached | the error envelope; the session pauses |
| `ping` | every 15 s | `{}` |

A stream ends when its replay closes (D17): a tab left open on a closed replay says it dropped, and holds none of the day. `chart_points` is read by no page since D17, whose charts read `series`; it stays one release so that a page open through a deploy still works. It carries only the points the chart needs since the last send (one per second of the day passed, thinned to at most 120 points per event), so the browser draws three batches a second, not sixty frames. The chain is not in the stream: `chain_version` tells the dashboard a new chain is available, and it fetches `…/chain` at most once a second while the chain panel is open.

## 8. Market data for the dashboard's charts

These read through `ssp-core`'s `feed` module, as `ssp-feed` does, with the dashboard's session instead of a service token; the first, what can be backtested, reads `catalogue`.

| Method and path | Request | Response |
| --- | --- | --- |
| `GET /api/v1/market/underlyings` | `?from&to&include_untrusted_days` | **what can be backtested** (PRJ-9): the catalogue below |
| `GET /api/v1/market/status` | | `{"trading_day":true,"session_open":true,"opens_ts","closes_ts","hold_on":false,"work_held":false,"held_jobs":0,"queued_work_starts_ts":null,"holidays_entered":true}` (PRJ-6): `session_open` is whether either exchange's F&O session is open, whatever the hold; `hold_on` is the admin's `market_hours_hold`; `work_held` is both, and only then are `held_jobs` counted and `queued_work_starts_ts` the close in force; `holidays_entered` false says the admin's holiday table is empty, so with the hold on every weekday holds |
| `GET /api/v1/market/days` | `?source=index:NIFTY|stocks|index_fno` | `{"days":[{"date","in_store":true,"seconds":23140,"expiry":"2026-10-28","schema_version":2,"axis_trusted":true}]}`; `axis_trusted` is false for a schema-1 index day (row 28); an index with no chain in the archive has no days (D18) |
| `GET /api/v1/market/instruments` | `?q=NIFTY 25000 CE&date&kind&underlying&limit&cursor`; `underlying` keeps one underlying's securities (D19: `?underlying=NIFTY&kind=FUT&date=` lists that day's futures) | page of `{"security_id","key","kind","underlying","expiry","strike_paise","option_type","lot_size"?,"first_date","last_date"}` |
| `GET /api/v1/market/instruments/{security_id}` | | the instrument and its attributes |
| `GET /api/v1/market/chain` | `?underlying=NIFTY&ts` (or `date` + `time=09:20:00`) | `{"ts","spot_paise","vix_x100","expiry","forward_paise","risk_free_rate_ppb","strikes":[{"strike_paise","ce":{"security_id","ltp_paise","bid_paise","ask_paise","oi","volume","iv","delta"},"pe":{…}}]}`; strikes absent at that second are absent (rule 5), IV and delta from `greeks` (ENG-7) with the admin's rate in force (ENG-8), `null` with none |
| `GET /api/v1/market/bars` | `?security_id&date&timeframe=1m|3m|5m|15m|…&source=derived|candles` | `{"source","bars":[{"ts","open_paise","high_paise","low_paise","close_paise","volume","partial","gapped"}]}`; `derived` per BAR-3 (the seconds after `ts` up to the bar's end), `candles` per BAR-2 (`422 unconfigured` until tickvault writes candles, BAR-4) |
| `GET /api/v1/market/series` | `?security_id&date&fields=ltp,bid,ask,oi&from_ts&to_ts&origin` | per-second values for one security, at most one day; `origin` (as the market data API names it) says which of an id's sources to read when it has more than one (an index's spot, [security-id-plan](../../market_data/next/security-id-plan.md)), and is refused for an id with one |

### What can be backtested: `GET /api/v1/market/underlyings`

**The catalogue** (PRJ-9; `ssp-core::catalogue`, [architecture](architecture.md) §2) lists every underlying the archive holds, what it has, and whether it can be backtested. Any signed-in user may read it. `ssp-feed` answers the same object to applications as `GET /api/feed/v1/underlyings` ([feed-api-plan](../../market_data/next/feed-api-plan.md) §4). **The dashboard's underlying picker, the builder's validation (`E_UNDERLYING`, `W_NOT_BACKTESTABLE`, [strategy-spec](../../engine/next/strategy-spec.md) §9) and a run's refusal (`422 not_backtestable`, §4) read this one answer;** nothing else lists underlyings. A3 builds it for the index chains and India VIX and A6 serves it; B3 added the index futures, the `INDICES_FnO` spots, the stocks and their futures (2026-10-31, [the market data build log](../../market_data/build-log.md) B3): an index lists its `INDICES_FnO` spot after its chain's and its futures after its options, an index only `INDICES_FnO` holds lists those two alone, and every stock follows the indices with its futures and its equity.

**Query:** `from` and `to`, IST dates, both optional: a range narrows every day count and the check to it, and without one each instrument is checked over all its days. `include_untrusted_days`, `true` or `false` (the default), counts schema-1 index days as usable, as a run with that field does (row 28).

```json
{ "as_of_ts": 1793257200000,
  "range": { "from": "2026-09-01", "to": "2026-10-29" },
  "include_untrusted_days": false,
  "underlyings": [
    { "name": "NIFTY", "kind": "index", "exchange": "NSE", "derivatives_segment": "NFO",
      "instruments": [
        { "instrument": "spot", "source": "INDICES/NIFTY", "canonical": true,
          "first_date": "2026-09-01", "last_date": "2026-10-29", "days": 40 },
        { "instrument": "options", "source": "INDICES/NIFTY",
          "first_date": "2026-09-01", "last_date": "2026-10-29", "days": 40, "trusted_days": 40,
          "backtestable": true, "reasons": [] } ],
      "untrusted_days": [], "unregistered_days": [],
      "backtestable": true, "reasons": [] },
    { "name": "INDIAVIX", "kind": "index", "exchange": "NSE", "derivatives_segment": "NFO",
      "instruments": [
        { "instrument": "spot", "source": "INDICES/NIFTY", "canonical": true,
          "first_date": "2026-09-01", "last_date": "2026-10-29", "days": 40 } ],
      "untrusted_days": [], "unregistered_days": [],
      "backtestable": false,
      "reasons": [ { "code": "no_tradable_instrument", "instrument": null,
                     "message": "INDIAVIX has no option, future or equity in the archive" } ] },
    { "name": "NIFTYNXT50", "kind": "index", "exchange": null, "derivatives_segment": null,
      "instruments": [
        { "instrument": "spot", "source": "INDICES/NIFTYNXT50", "canonical": true,
          "first_date": "2026-10-28", "last_date": "2026-10-29", "days": 2 },
        { "instrument": "options", "source": "INDICES/NIFTYNXT50",
          "first_date": "2026-10-28", "last_date": "2026-10-29", "days": 2, "trusted_days": 2,
          "backtestable": false,
          "reasons": [ { "code": "unclassified", "instrument": "options",
                         "message": "NIFTYNXT50 is in the archive, but no exchange is classified for it" } ] } ],
      "untrusted_days": [], "unregistered_days": ["2026-10-28", "2026-10-29"],
      "backtestable": false,
      "reasons": [ { "code": "unclassified", "instrument": null,
                     "message": "NIFTYNXT50 is in the archive, but no exchange is classified for it" } ] } ] }
```

(`NIFTYNXT50` stands for an index tickvault might start saving; the archive holds none on 2026-10-30.)

| Field | Type | Meaning |
| --- | --- | --- |
| `as_of_ts` | integer, Unix ms | when the catalogue was built from its inputs |
| `range` | `{"from","to"}`, or `null` | the range asked for |
| `include_untrusted_days` | bool | as asked |
| `underlyings` | array | ordered by `kind` (every index, then every stock), then by `name` byte by byte |
| `.name` | string | the archive's own name: an index's folder under `INDICES/`, `INDIAVIX`, or a stock's tradingsymbol, verbatim |
| `.kind` | `"index"` or `"stock"` | an `INDICES/` folder and India VIX are indices; a row of the `STOCKS` header is a stock |
| `.exchange` | `"NSE"`, `"BSE"` or `null` | the classifier's ([architecture](architecture.md) §2); `null` when it has no row (`unclassified`) |
| `.derivatives_segment` | `"NFO"`, `"BFO"` or `null` | the segment of that exchange, as the keys spell it (SID-3) |
| `.instruments` | array | one entry per instrument and source, ordered `spot`, `options`, `futures`, `equity`, then by `source` |
| `..instrument` | `"spot"`, `"options"`, `"futures"` or `"equity"` | `spot` is an index's or India VIX's, `equity` a stock's own (cash) leg |
| `..source` | string | the archive folder it is read from: `INDICES/<NAME>`, `INDICES_FnO` or `STOCKS` |
| `..canonical` | bool, `spot` only | true for the id's canonical source (SRC-6: an index's own chain file; India VIX's is NIFTY's); the `INDICES_FnO` spot leg is `false`. Only canonical sources are listed for India VIX; another chain's VIX is read by `origin` (§8's `series`) |
| `..first_date`, `..last_date` | IST dates, or `null` with no day | the first and last of `days` |
| `..days` | integer | the days the archive holds for it in the range: an index chain's day files (its segments counted as one day), or, for a matrix source, the registered days whose day record lists one of its ids |
| `..trusted_days` | integer, `options` only | of `days`, those whose strike axis is trusted: schema 2, not `axis_untrusted` (row 28) |
| `..backtestable` | bool, `options`, `futures` and `equity` only | whether a run trading it can be made over the range |
| `..reasons` | array, `options`, `futures` and `equity` only | why not, in the order of the table below; empty when `backtestable` |
| `.untrusted_days` | IST dates | its index chain days in the range whose axis is untrusted (row 28) |
| `.unregistered_days` | IST dates | its index chain days in the range that the registry does not hold yet: today's, until `registry_check` runs after the close, an unclassified underlying's, or a day registration refused whole |
| `.backtestable` | bool | true when at least one of its instruments is |
| `.reasons` | array | the reasons that hold for the underlying as a whole: `unclassified` (also listed under each of its tradable instruments) and `no_tradable_instrument` |

**The reasons**, each `{"code", "instrument", "message"}` plus the fields named here. `instrument` is `"options"`, `"futures"`, `"equity"`, or `null` at the underlying's level. The `message` is exactly this text with the braces filled in. Without a range, "the range's first day" is the instrument's first day and "in the range" means all its days. `{kind}` is the row's instrument kind: `index_option` for options, `index_future` or `stock_future` for futures, `equity_intraday` for equity (B4 also checks `equity_delivery` when a BTST or positional run is made).

| `code` | Holds when | `message` | Fields |
| --- | --- | --- | --- |
| `unclassified` | the classifier has no row for the underlying | `{name} is in the archive, but no exchange is classified for it` | |
| `no_tradable_instrument` | the archive holds no option, future or equity of it (India VIX) | `{name} has no option, future or equity in the archive` | |
| `no_days` | the instrument has no day in the range | `the archive holds no {instrument} day of {name} from {from} to {to}` | `from`, `to` |
| `no_trusted_days` | every options day in the range has an untrusted axis, and `include_untrusted_days` is false | `every options day of {name} from {from} to {to} has an untrusted strike axis (row 28)` | `from`, `to` |
| `no_lot_size` | a contract the range's days trade, whether or not it expires in the range (each options day's chain `expiry_date`, and from B3 each future listed on those days), has no `lot_sizes` row whose `first_expiry` is on or before its expiry | `no {kind} lot size of {name} applies to the contract expiring on {expiry}` | `kind`, `expiry`: the earliest such contract |
| `no_charge_rate` | a component and side that `charge_rates` holds rows for, for the exchange and the kind, has none in force on the range's first day; or the exchange has no rows of that kind at all. `equity` needs `equity_intraday` and `equity_delivery`: a day's close decides which a leg pays (SIM-9), so an intraday strategy alone is not held back by a reason of kind `equity_delivery` | `no {component} rate for {side} on {exchange} {kind} is in force on {date}`, or `{exchange} has no {kind} charge rates` | `exchange`, `kind`, and `component`, `side`, `date` for the first form; once per component and side, or once per kind |
| `no_session` | no `market_sessions` row of the exchange's segment (`fo` for options and futures, `cm` for equity) is in force on the range's first day | `no {exchange} {segment} session is in force on {date}` | `exchange`, `segment`, `date` |

**Served from memory.** `ssp-app` builds the catalogue from the archive's listing and headers (`calendar`), the registry and its `tables` rows, keeps it in memory, and builds it again after each `registry_check` and each admin change to `lot_sizes`, `charge_rates` or `market_sessions`, so a request never opens the archive (a target of under 50 ms, measured in A6, rule 19). `ssp-feed` builds the same object from the same inputs, with its admin rows read through its role `ssp_feed` ([architecture](architecture.md) §5, §7) and built again every minute and whenever the registry grows.

## 9. Admin

All `admin` only; every state change writes an audit event ([accounts-and-access](../../completed/accounts/accounts-and-access.md) §4). The admin reads users' strategies and results through the user routes above (§1). One read is every signed-in user's: `GET /api/v1/brokerage-plans` answers the same rows as the admin's list, so run setup and a hold-out's spend can offer them (ACC-6); only the admin changes them.

| Method and path | Purpose |
| --- | --- |
| `GET /api/v1/admin/users`, `POST …/users` (`{"username"}`, role `user` always; no account holds an email, ACC-1), `PATCH …/users/{id}` (`active`, `storage_quota_bytes`: null falls back to `default_user_quota_bytes`), `POST …/users/{id}/reset-password` | accounts; create and reset answer `{"user":{…},"one_time_password"}` once, never again |
| `GET /api/v1/admin/usage` | per user: storage bytes (`storage_known` false when a finished item has no counter, data-model §3), runs, sweeps, analyses, running jobs, last sign-in |
| `GET /api/v1/admin/jobs`, `POST …/jobs/{id}/cancel` | every user's jobs, held ones with when they start; each with its `owner` (`{id, username}`, null for the system's) and its `name`, the run's for a run, the sweep's (its run fields' name) for a sweep or walk-forward, the run's it analyses for an analysis of a run, null otherwise; the cancel answers `202 {"job_id","cancelled"}`, `true` when a queued job, or one claimed but not started, ends at once with its run, sweep or analysis, `false` when a running one is asked to stop |
| `GET /api/v1/admin/storage`, `PUT …/storage/budget` (`{"cache_budget_gib"}`, a whole number from 0) | the replay store (CACHE-3) and disks: `{"store":{"configured","budget_gib","used_bytes","stored_days","days":[{"date","bytes","last_replayed_ts"}]},"disks":[{"path","free_bytes","total_bytes"}]}`; a budget is enforced at once, answering `{"cache_budget_gib","used_bytes","evicted","pinned"}` |
| `POST /api/v1/admin/store/transcode` (`{"from","to"}`), `POST …/store/evict` (`{"dates"}`) | build or drop whole days, every source of each: a transcode is a job, held while the market is open only when the admin's hold is on, that skips a day already stored and answers `202 {"job_id","days"}`; a registration queues one for the days it adds; an eviction answers as a budget does, leaving a day in use |
| `GET/POST/PATCH /api/v1/admin/lot-sizes`, `…/charges`, `…/sessions`, `…/brokerage-plans`, `POST …/{table}/{id}/verify` | the SIM-4 tables and the brokerage plans (`{"name","instrument_kind","per_order_paise","pct","cap_paise","effective_from"}`; a `pct` of 0 beside a fee per order, and a `cap_paise` of 0, are refused, since brokerage is the least of them and either charges nothing, D14, simulator §6's formula); overlapping rows refused |
| `POST /api/v1/admin/lot-sizes/import` | NSE's `fo_mktlots.csv` (an upload, at most 1 MiB): stock lot sizes by contract month, each row unverified until verified (the costs reference §7) |
| `GET/POST /api/v1/admin/market-events`, `DELETE …/market-events/{id}` | the event calendar the analytics break results down by: `{"date","kind","description","source"}` |
| `GET/POST /api/v1/admin/risk-free-rates`, `PATCH …/risk-free-rates/{id}` | the repo rate (ENG-8): `{"effective_from","rate_pct":"5.50","note"}`, stored in ppb; the list newest first with who entered each; a second row for one date is `409`, a correction is a `PATCH` with a note |
| `GET/POST /api/v1/admin/holidays`, `DELETE …/holidays/{id}` | `exchange_holidays` (PRJ-6): `{"date","exchange":"NSE","description","source"}` |
| `GET /api/v1/admin/settings`, `PUT …/settings/{key}` | the `settings` rows ([data-model](data-model.md) §4); `market_hours_hold` takes only `true` or `false` (`400 validation_failed` otherwise), and absent reads as off (PRJ-6, D8) |
| `GET /api/v1/admin/audit` | the audit log, paged, newest first: `id`, `at_ts`, `actor_id`, `actor_username`, `action`, `target_kind`, `target_id`, `target_name` (the user's username, the strategy's, run's or brokerage plan's name, the sweep's run-fields name or the job's kind; null for any other kind or a target since removed), `access_email`, `address`, `detail` |
| `GET /api/v1/admin/market` | `{"registry":{"ids","last_check","last_rebuild"},"archive":{"sources":[{"source","days","registered","first_date","last_date"}]},"store" (as `GET …/storage`),"candles":{"available"},"risk_free_rate":{"effective_from","rate_ppb","entered_ts","age_days"},"lot_refresh":{"configured","last":{"status","finished_ts","error","summary"}}}`; `registry` and `archive` are null with no archive, `risk_free_rate` with no row |
| `POST /api/v1/admin/market/lot-refresh` | queues a `lot_refresh` now, held in the session like every job; `202 {"job_id"}`, `409` with one waiting, `422 unconfigured` with no `SSP_LOT_MASTER_URL` |
| `POST /api/v1/admin/market/registry-check` | queues a `registry_check` that also runs the rebuild check, held in the session like every job; `202 {"job_id"}` |

## 10. Job progress

`GET /api/v1/jobs` (the user's own; admin sees all on the admin route) and `GET /api/v1/jobs/stream` (server-sent events): a `job` event per change of any of the user's jobs, at most once a second per job, `{"job_id","kind","target","status","progress":{"days_done","days_total","pnl_paise"}|{"trials_done","trials_total"},"reason":null|"requeued_at_open"|"awaiting_registration","starts_after_ts":null|…,"error","created_ts","started_ts":null|…,"finished_ts":null|…}`. With the admin's hold on, a job held by it is `queued` with `starts_after_ts`, and one stopped at the open (or when the hold is turned on in the session) comes back `queued` with `"reason":"requeued_at_open"` (PRJ-6); with it off, `starts_after_ts` is null. `reason` is the job's `last_reason`; a run waiting for day registration is `queued` with `awaiting_registration`. This is the only live signal a background run sends (ENG-5).

## 11. Rate limits and sizes

| What | Limit |
| --- | --- |
| login | [accounts-and-access](../../completed/accounts/accounts-and-access.md) §5 |
| every `/api/` route, per session | 20 requests a second, burst 40 (a target); `429` with `Retry-After`; the dashboard's own files are outside it (below) |
| job creation (runs, sweeps, analyses, adjustments), per user | 30 a minute; plus the queue limits of [data-model](data-model.md) §4 (`409 limit_reached` when the user has `max_queued_jobs_per_user`, 50, queued) |
| request body | 1 MiB |
| `market/series` | one security, one day; `market/chain` one second |
| open SSE streams per session | 16 (D18, 2026-11-26: every open tab holds the jobs stream, so four tabs left none for a replay) |

The per-session limit counts the routes only: everything under `/api/` (an unknown `/api/…` path's `404` included). What the dashboard's file server answers, `index.html` for every page path, the JS and CSS chunks, the fonts, the Plotly bundles and the icons, spends nothing from it (D3, 2026-11-23), because a cold first load fetches more files at once than the burst holds and a `429` on one chunk fails the page. Those files still need a valid Access JWT, as every path but `GET /health` does. **What a browser keeps of them (D16):** a page, an icon and any other file answer `Cache-Control: no-cache`, so a browser asks each time and gets `304` while nothing changed; a file under `/assets/`, whose name is its content, answers `private, max-age=31536000, immutable`, and one of an older release is `404`, never the page. Without this a browser showed the dashboard of an older release for hours after a deploy.

## 12. Tests that must exist

In `tests/integration/app/` (RULES.md rule 12): every route's success and its documented errors; the error envelope's shape on every error; pagination's cursor stable under inserts; the isolation table test of [accounts-and-access](../../completed/accounts/accounts-and-access.md) §8 over every route here, with a grantee and the admin as extra callers (reads allowed where §1 says, every write `404`); the replay stream sends no more than three `state` events in any one-second window at 60x (a test clock), and every fill arrives in a `state` batch; the trade filters (DTE 0–6, weekday, month) recompute metrics on the filtered set; an adjustment answers in the request, records one trial, queues one analysis, and answers `200` with no new trial when repeated; `ohlc` and `hybrid` answer `422 unconfigured` while no candles exist, and a document using bars run as `per_second` answers `422 validation_failed` with `E_SERIES_FOR_MODE`; a sweep body with a document path is refused, and a random sweep with a seed draws the same trials twice; a range touching a locked hold-out answers `409 holdout_locked`; with a test clock inside the session and the hold off, every job kind starts and finishes, a replay with a strategy opens and plays, and `market/status` says the session is open and nothing is held; with the hold on, a run is accepted with `starts_after_ts`, a replay with a strategy answers `409 market_open`, a replay without one opens, and `market/status` reports the hold; turning the hold off releases queued work and turning it on stops running work, with no restart; CSRF on every state-changing route; **the catalogue** (§8): over a fixture archive and admin rows built for each case, every reason of its table with its exact message and fields, none when every row is present, the order of underlyings and instruments, a range narrowing the counts, and `include_untrusted_days` turning `no_trusted_days` into usable days; a run, a sweep and a hold-out spend over a range it cannot back answer `422 not_backtestable` with the same reasons and make no job; `strategies/validate` gives `E_UNDERLYING` for a name the archive lacks and `W_NOT_BACKTESTABLE` with the reasons for one it cannot back; a burst of 60 of the dashboard's files all answer `200` while the session's API calls are still refused past their burst of 40 (§11).

# The dashboard's HTTP API: a plan

**Status: decided 2026-10-29 (STK-6: one origin served by axum; the engine's ENG-5: background runs never stream frames, replays update at most three times a second); the routes and payloads are the planning agent's build choices. Nothing is built.** This is `ssp-app`'s API, under `/api/v1`, for the dashboard only. The market data API for other applications is `ssp-feed`'s, under `/api/feed/v1` ([feed-api-plan](../../market_data/next/feed-api-plan.md)). Authentication and isolation are [accounts-and-access](accounts-and-access.md); the tables are [data-model](data-model.md).

## 1. Conventions

- **JSON** in and out (`application/json`), UTF-8, field names `snake_case`. Large result tables also offer `?format=arrow` (Arrow IPC stream) for the charts; the dashboard uses it for equity and daily series.
- **Money** is integer paise in every payload (SIM-5), field names ending `_paise`; **prices** likewise. The dashboard formats rupees. **Times** are Unix ms (`*_ts`) and IST dates (`*_date`, `YYYY-MM-DD`).
- **Ids** are UUID strings except `security_id` (an integer, SID-2).
- **Every route but `GET /health` and `POST /api/v1/auth/login`** needs a valid Access JWT and a session; every state-changing route also needs `X-SSP-CSRF` ([accounts-and-access](accounts-and-access.md) §5). "Who" below is `user` (any signed-in account, on its own resources) or `admin`.
- **Not found and not yours look the same:** `404 not_found` ([accounts-and-access](accounts-and-access.md) §3).

### The error envelope

```json
{ "error": { "code": "validation_failed", "message": "leg 2: strike rule needs an offset",
             "details": [ { "path": "legs[1].strike.offset", "problem": "required" } ],
             "request_id": "01JB…" } }
```

| Status | `code` values |
| --- | --- |
| 400 | `bad_request`, `validation_failed` |
| 401 | `access_required`, `invalid_credentials`, `session_expired`, `identity_mismatch`, `account_disabled` |
| 403 | `csrf`, `password_change_required`, `forbidden` (a user on an admin route) |
| 404 | `not_found` |
| 409 | `conflict` (a name taken, a job already finished), `limit_reached` (§9) |
| 413 | `too_large` (a Python source over 256 KiB, a span over a route's limit) |
| 422 | `unconfigured` (e.g. OHLC mode before candles exist, row 18; the store with no budget) |
| 429 | `rate_limited`, with `Retry-After` |
| 500 | `internal` (the message never carries internals; the `request_id` finds the log line) |

### Pagination

List routes take `limit` (default 50, maximum 500) and `cursor` (opaque, from the last response) and answer:

```json
{ "items": [ … ], "next_cursor": "eyJ0…" | null, "total": 1234 }
```

`total` is exact for lists under 10,000 rows and `null` above.

## 2. Health and the session

| Method and path | Who | Request | Response |
| --- | --- | --- | --- |
| `GET /health` | anyone (loopback only through nginx; behind Access from outside) | | `{"status":"ok"|"unconfigured","version":"…","db":"ok","archive_days":502,"store_days":40}` |
| `POST /api/v1/auth/login` | anyone past Access | `{"username","password"}` | `200 {"user":{…},"csrf_token":"…"}` and the `ssp_session` cookie; errors per [accounts-and-access](accounts-and-access.md) §2 |
| `POST /api/v1/auth/logout` | user | | `204` |
| `GET /api/v1/auth/me` | user | | `{"user":{"id","username","email","role","must_change_password"},"csrf_token","access_email","session_expires_ts"}` |
| `POST /api/v1/auth/change-password` | user | `{"current_password","new_password"}` | `204`; revokes the user's other sessions |

## 3. Strategies

| Method and path | Request | Response |
| --- | --- | --- |
| `GET /api/v1/strategies` | `?kind=builder|python&archived=false&limit&cursor` | page of `{"id","name","kind","latest_version","updated_at","runs":12}` |
| `POST /api/v1/strategies` | `{"name","kind","description","spec"?: {…}, "source"?: "…py"}` | `201 {"id","version":1}`; the first version is validated and saved |
| `GET /api/v1/strategies/{id}` | | `{"id","name","kind","description","latest_version","versions":[{"version","created_at"}]}` |
| `PATCH /api/v1/strategies/{id}` | `{"name"?, "description"?, "archived"?}` | the strategy; never changes a version |
| `DELETE /api/v1/strategies/{id}` | | `204`, only when no run cites it (`409 conflict` otherwise: archive it instead) |
| `POST /api/v1/strategies/{id}/versions` | `{"spec"}` or `{"source"}` | `201 {"version":n}`; a new immutable version (SPEC-3) |
| `GET /api/v1/strategies/{id}/versions/{version}` | | `{"version","spec"|"source","sdk_version","schema_version","created_at"}` |
| `POST /api/v1/strategies/validate` | `{"kind","spec"|"source"}` | `200 {"valid":true,"warnings":[…],"resolved":{…}}` or `400 validation_failed` with paths; a builder spec is checked against [strategy-spec](../../engine/next/strategy-spec.md); a Python source is compiled (syntax only) and its declared parameters read, without running it |
| `GET /api/v1/strategies/schema` | | the builder's JSON Schema, which the builder form is generated from |

## 4. Runs and their results

**Create** — `POST /api/v1/runs`:

```json
{ "strategy_id": "…", "strategy_version": 3, "name": "straddle Oct",
  "date_from": "2026-08-01", "date_to": "2026-10-28",
  "day_filter": { "weekdays": [1,2,3,4,5], "dte": [0,1,2], "exclude_dates": [] },
  "data_mode": "second", "timeframe": null,
  "fill_model": "next_touch", "slippage_pct": "0.5",
  "capital_paise": 50000000,
  "analysis": "none" }
```

`data_mode` is `second`, `ohlc` or `hybrid` (ENG-3, ENG-4); `ohlc` and `hybrid` answer `422 unconfigured` until candles exist (row 18). `fill_model` is `next_touch` (SIM-1), `same_touch` or `ltp`. `slippage_pct` is a decimal string or null (SIM-3, null shown as unset). `capital_paise` may be null (row 20: P&L-only metrics then). `analysis` is `none`, `validation` or `full` (an analysis job queued after the run). Response `202 {"run_id","job_id","position_in_queue":0}`.

| Method and path | Request | Response |
| --- | --- | --- |
| `GET /api/v1/runs` | `?strategy_id&status&limit&cursor` | page of `{"id","name","strategy":{…},"date_from","date_to","status","days_done","days_total","metrics":{headline}}` |
| `GET /api/v1/runs/{id}` | | the run's configuration, status, `metrics` summary, `cost_rows_unverified`, links to its results |
| `POST /api/v1/runs/{id}/cancel` | | `202`; `409` if already finished |
| `DELETE /api/v1/runs/{id}` | | `204`; `409` if a sweep or an analysis cites it |
| `GET /api/v1/runs/{id}/metrics` | | `metrics.json` whole ([analytics-plan](../../engine/next/analytics-plan.md) §2): each metric with its value, unit, sample size and interval where one exists |
| `GET /api/v1/runs/{id}/trades` | filters below | page of trade rows ([data-model](data-model.md) §3 `trades.parquet`) |
| `GET /api/v1/runs/{id}/fills` | `?trade_id&limit&cursor` | page of fill rows |
| `GET /api/v1/runs/{id}/daily` | `?format=json|arrow` + the day filters | every day of the run |
| `GET /api/v1/runs/{id}/equity` | `?format=json|arrow&date` | the downsampled curve, or one day's |
| `GET /api/v1/runs/{id}/events` | `?date&kind&limit&cursor` | page of events |
| `GET /api/v1/runs/{id}/breakdown` | `?by=dte|weekday|month|hour|exit_reason|leg` + filters | `{"by","rows":[{"key","trades","win_rate","net_pnl_paise","avg_win_paise","avg_loss_paise","max_profit_paise","max_loss_paise"}]}` |
| `POST /api/v1/runs/compare` | `{"run_ids":[…≤ 6]}` | the headline metrics side by side and their daily series aligned by date |

**Trade and day filters** (on `trades`, `daily`, `breakdown`): `dte` (a list, e.g. `dte=0,1,2`; DTE 0–6 as the operator asked, any integer accepted), `dte_basis=calendar|trading`, `weekday` (1–5), `month` (`2026-09`), `date_from`, `date_to`, `side`, `leg`, `exit_reason`, `result=win|loss`, `sort=entry_ts|net_pnl|mae|mfe`, `order=asc|desc`. A filtered result says how many trades the filter kept, and its metrics are recomputed on the filtered set, never mixed with the unfiltered.

## 5. Sweeps and walk-forward

| Method and path | Request | Response |
| --- | --- | --- |
| `POST /api/v1/sweeps` | `{"strategy_id","strategy_version","kind":"grid"|"random","grid":{"legs[0].stop_loss.value":[20,25,30],"entry.time":["09:20","09:30"]},"samples"?:200,"objective":"net_pnl"|"sharpe"|"calmar"|…, …the run fields of §4}` | `202 {"sweep_id","trials_total","job_id"}`; the grid's parameter paths are validated against the spec |
| `POST /api/v1/sweeps/walk-forward` | `{…as above, "split":{"in_sample_days":60,"out_of_sample_days":20,"anchored":false,"step_days":20}}` | `202`; each window's in-sample best is run out of sample, every trial recorded (VAL-1) |
| `GET /api/v1/sweeps` / `{id}` | | the sweep, its status, the best trial by objective, `trials_total` and the strategy's lifetime trial count |
| `GET /api/v1/sweeps/{id}/trials` | `?sort&limit&cursor` | page of `{"trial_index","parameters","metrics","run_id","is_oos","window"}` |
| `GET /api/v1/sweeps/{id}/surface` | `?x=<param>&y=<param>&metric=` | the values for a heatmap; other parameters fixed at the best trial's, which the response names |
| `POST /api/v1/sweeps/{id}/cancel`, `DELETE /api/v1/sweeps/{id}` | | as for runs; deleting keeps the trial count (data-model §3) |

A sweep's size is capped (`trials_total` ≤ `SSP_MAX_TRIALS_PER_SWEEP`, a target of 5,000) and answers `413 too_large` above.

## 6. Analyses

| Method and path | Request | Response |
| --- | --- | --- |
| `POST /api/v1/analyses` | `{"subject_kind":"run"|"sweep"|"compare","subject_ids":[…],"kind":"validation"|"monte_carlo"|"regimes"|"full","parameters":{…},"seed"?:123}` | `202 {"analysis_id","job_id"}`; a seed is drawn and stored when none is given (VAL-1) |
| `GET /api/v1/analyses/{id}` | | status, `summary`, the list of figures and tables |
| `GET /api/v1/analyses/{id}/report` | | `report.json`: each number with its sample size and interval (ANA-2) |
| `GET /api/v1/analyses/{id}/figures/{name}` | | a Plotly figure specification, drawn as is by the dashboard (ANA-3) |
| `GET /api/v1/analyses/{id}/tables/{name}` | `?format=json|arrow` | a table |

What each `kind` computes is [analytics-plan](../../engine/next/analytics-plan.md).

## 7. Replays

A replay is one day, watched, with an optional strategy attached (ENG-5). The session lives in `ssp-app`'s memory; one per user (`SSP_MAX_REPLAYS_PER_USER`).

| Method and path | Request | Response |
| --- | --- | --- |
| `POST /api/v1/replays` | `{"date","underlying":"NIFTY","securities"?:[ids],"strategy"?:{"strategy_id","strategy_version","fill_model","slippage_pct","capital_paise"}}` | `201 {"replay_id","grid":{"first_ts","last_ts","seconds":23140,"gaps":[[from,to],…]}}`; opening an older session of the same user closes it first (and says so) |
| `POST /api/v1/replays/{id}/control` | `{"action":"play"|"pause"|"seek"|"speed"|"step","ts"?, "speed"?: 1|2|5|10|30|60, "seconds"?: 1}` | `200 {"state"}`; `seek` to any second of the day, `step` while paused |
| `GET /api/v1/replays/{id}` | | the current state (as the `state` event) |
| `GET /api/v1/replays/{id}/chain` | `?ts` | the option chain at that second (as §8), for the chain panel when paused |
| `DELETE /api/v1/replays/{id}` | | `204`; also closed after 30 min idle |
| `GET /api/v1/replays/{id}/stream` | | **server-sent events**, below |

**The stream** sends **at most three `state` events a second** whatever the speed: at 60x the server advances sixty seconds of the day per wall second and sends the state as it stands at each send, never every second it passed. Its events:

| Event | When | `data` |
| --- | --- | --- |
| `state` | ≤ 3 per second while playing, and once after every control | `{"ts","speed","playing","spot_paise","vix_x100","chart_points":[{"ts","price_paise"}…since the last state],"positions":[{"leg","security_id","qty","avg_paise","ltp_paise","pnl_paise"}],"pnl":{"realised_paise","unrealised_paise","charges_paise","slippage_paise"},"chain_version":n}` |
| `fill` | each fill, batched into the next `state` send | `{"ts","leg","security_id","side","qty","price_paise","reason"}` |
| `event` | strategy decisions worth showing (an entry armed, a filter skip, a re-entry) | `{"ts","kind","detail"}` |
| `gap` | the clock crosses seconds with no frame | `{"from_ts","to_ts"}` |
| `end` | the day's last second | `{"summary":{…the day's metrics}}` |
| `error` | the strategy or the reader failed | the error envelope; the session pauses |
| `ping` | every 15 s | `{}` |

`chart_points` carries only the points the chart needs since the last send (one per second of the day passed, thinned to at most 120 points per event), so the browser draws three batches a second, not sixty frames. The chain is not in the stream: `chain_version` tells the dashboard a new chain is available, and it fetches `…/chain` at most once a second while the chain panel is open.

## 8. Market data for the dashboard's charts

These read through `ssp-core`'s `feed` module, as `ssp-feed` does, with the dashboard's session instead of a service token.

| Method and path | Request | Response |
| --- | --- | --- |
| `GET /api/v1/market/days` | `?source=index:NIFTY|stocks|index_fno` | `{"days":[{"date","in_store":true,"seconds":23140,"expiry":"2026-10-28"}]}` |
| `GET /api/v1/market/instruments` | `?q=NIFTY 25000 CE&date&kind&limit&cursor` | page of `{"security_id","key","kind","underlying","expiry","strike_paise","option_type","lot_size"?,"first_date","last_date"}` |
| `GET /api/v1/market/instruments/{security_id}` | | the instrument and its attributes |
| `GET /api/v1/market/chain` | `?underlying=NIFTY&ts` (or `date` + `time=09:20:00`) | `{"ts","spot_paise","vix_x100","expiry","forward_paise","strikes":[{"strike_paise","ce":{"security_id","ltp_paise","bid_paise","ask_paise","oi","volume","iv","delta"},"pe":{…}}]}`; strikes absent at that second are absent (rule 5), IV and delta from `greeks` (ENG-7) |
| `GET /api/v1/market/bars` | `?security_id&date&timeframe=1m|3m|5m|15m|…&source=derived|candles` | `{"source","bars":[{"ts","open_paise","high_paise","low_paise","close_paise","volume","partial","gapped"}]}`; `derived` per BAR-3, `candles` per BAR-2 (`422 unconfigured` until row 18) |
| `GET /api/v1/market/series` | `?security_id&date&fields=ltp,bid,ask,oi&from_ts&to_ts` | per-second values for one security, at most one day |

## 9. Admin

All `admin` only; every state change writes an audit event ([accounts-and-access](accounts-and-access.md) §4).

| Method and path | Purpose |
| --- | --- |
| `GET /api/v1/admin/users`, `POST …/users`, `PATCH …/users/{id}` (`active`, `email`), `POST …/users/{id}/reset-password` | accounts; create and reset return the one-time password once |
| `GET /api/v1/admin/usage` | per user: storage bytes, runs, sweeps, analyses, running jobs, last sign-in (no content, row 21) |
| `GET /api/v1/admin/jobs`, `POST …/jobs/{id}/cancel` | every user's jobs |
| `GET /api/v1/admin/storage`, `PUT …/storage/budget` (`{"cache_budget_gib"}`) | the replay store (CACHE-3) and disks |
| `POST /api/v1/admin/store/transcode` (`{"from","to","sources"}`), `POST …/store/evict` (`{"dates"}`) | build or drop days |
| `GET/POST/PATCH /api/v1/admin/lot-sizes`, `…/charges`, `POST …/{table}/{id}/verify` | the SIM-4 tables; overlapping rows refused |
| `GET /api/v1/admin/settings`, `PUT …/settings/{key}` | the `settings` rows ([data-model](data-model.md) §4) |
| `GET /api/v1/admin/audit` | the audit log, paged |
| `GET /api/v1/admin/market` | registry size, archive days per source, store state, candle availability |

## 10. Job progress

`GET /api/v1/jobs` (the user's own; admin sees all on the admin route) and `GET /api/v1/jobs/stream` (server-sent events): a `job` event per change of any of the user's jobs, at most once a second per job, `{"job_id","kind","target_id","status","progress":{"days_done","days_total","pnl_paise"}|{"trials_done","trials_total"},"error"}`. This is the only live signal a background run sends (ENG-5).

## 11. Rate limits and sizes

| What | Limit |
| --- | --- |
| login | [accounts-and-access](accounts-and-access.md) §5 |
| any route, per session | 20 requests a second, burst 40 (a target); `429` with `Retry-After` |
| job creation (runs, sweeps, analyses), per user | 30 a minute; plus the queue limits of [data-model](data-model.md) §4 (`409 limit_reached` when the user's queue holds 50 jobs) |
| request body | 1 MiB; Python sources 256 KiB |
| `market/series` | one security, one day; `market/chain` one second |
| open SSE streams per session | 4 |

## 12. Tests that must exist

In `tests/app/http/`: every route's success and its documented errors; the error envelope's shape on every error; pagination's cursor stable under inserts; the isolation table test of [accounts-and-access](accounts-and-access.md) §8 over every route here; the replay stream sends no more than three `state` events in any one-second window at 60x (a test clock), and every fill arrives in a `state` batch; the trade filters (DTE 0–6, weekday, month) recompute metrics on the filtered set; `ohlc` and `hybrid` answer `422 unconfigured` while no candles exist; CSRF on every state-changing route.

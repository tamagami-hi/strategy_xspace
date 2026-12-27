# Live prices for What if

For the operator. What if can run on the market of the running day (PRJ-29 to PRJ-31). Nothing here sends an order, and the app writes no market data.

## Where the prices come from

| Source | What it needs | Stands |
| --- | --- | --- |
| tickvault's unfinished file of the day, `MARKET_DATA/INDICES/<index>/<date>.bin` | nothing: compose mounts the folder read-only | built |
| the app's own line to Zerodha | the six values below | not built yet: with all six set, the day still comes from the file |

A minute appears 1 to 2 seconds after its end. If tickvault stops, its last minute appears 30 seconds after its end. A minute that nobody recorded stays missing and is named. It is never filled with the price before it.

The day of an index is held in memory from the moment live is turned on for it, 09:15 included, because the morning is read from the file. After the close the day stays until the date changes. A restart of the app empties the memory; the file gives the day back.

## The six values

They go into the stack's own `.env`, by hand. No script reads, copies or prints them.

- Live: `/srv/dev_stack/STRATEGY_SPACE/strategy_space/.env`
- Test stack: `/srv/backup/STRATEGY_SPACE/test/env/ssp_test.env`

| Name | What it is |
| --- | --- |
| `SSP_LIVE_TOKEN_URL` | the token service's address, `https://<host>/api/v1/token`, with no user, query or fragment in it |
| `SSP_LIVE_TOKEN_CF_CLIENT_ID` | the Client ID of the Cloudflare Access service token for that address |
| `SSP_LIVE_TOKEN_CF_CLIENT_SECRET` | the Client Secret of the same service token |
| `SSP_LIVE_TOKEN_TOTP_SEED` | the account's token API seed, base32 |
| `SSP_LIVE_KITE_API_KEY` | the Kite app's API key |
| `SSP_LIVE_KITE_USER_ID` | the Kite account's user id |

All six or none. With one missing or unusable nothing is fetched and nothing is connected, and the status names it, never its value. `SSP_RUNNING_DIR` and `SSP_INSTRUMENTS_DIR` are set by compose; leave them empty. The app reads the values at its start, so restart it after a change.

## The folders

Compose mounts three folders of `/srv/dev_stack/DATA_DOWNLOADER/MARKET_DATA` (`recorder_root` in `paths.json`) into the app, each read-only: `INDICES` and `INDICES_FnO` under `/data/running`, and `_instruments` at `/data/instruments`. The folder above them holds tickvault's own state and is never mounted. A deploy, a reload and the test stack's `up` refuse to start when one is missing. Nothing here ever makes one.

## What the status says

`GET /api/v1/live/status`, for every signed-in user.

| `state` | Meaning | What to do |
| --- | --- | --- |
| `off` | a value is missing or unusable, and tickvault's folder is not there either | see `missing_settings` and `unusable_settings` |
| `no_session` | no session today, or `hours_unknown`: no session row is in force | Admin → Sessions, Holidays |
| `waiting` | before the first price of the day | nothing |
| `live` | prices come; `last_price.from` says from the `line` or the `file` | with `file`, `reason` says why not the line: `not_set_up` when a value is missing |
| `stopped` | no price has come for 30 seconds; `no_file` when tickvault's file is not there or stands still | look at tickvault |
| `closed` | the session has ended; live is not turned on again that day | nothing |

`underlyings` lists the indices that live is on for, with the whole minutes held and the missing ones.

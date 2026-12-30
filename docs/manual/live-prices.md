# Live prices for What if

For the operator. What if can run on the market of the running day (PRJ-29 to PRJ-31). Nothing here sends an order, and the app writes no market data.

## Where the prices come from

| Source | What it needs |
| --- | --- |
| the app's own line to Zerodha | the six values below |
| tickvault's unfinished file of the day, `MARKET_DATA/INDICES/<index>/<date>.bin` | nothing: compose mounts the folder read-only |

The two are joined at whole minutes. The line gives a minute only when the options were heard all through it, with no silence longer than 5 seconds, and the index at its end. A packet counts as heard when the exchange's own time in it is at most 10 seconds old. The file gives every other one: the morning before live was turned on, and each hole of the line. Without the six values the file gives the whole day.

A minute appears 1 to 2 seconds after its end; one that the file fills into a hole of the line, 5 seconds after it. If tickvault stops, its last minute appears 30 seconds after its end. A minute that neither has stays missing and is named. It is never filled with the price before it.

The day of an index is held in memory from the moment live is turned on for it, 09:15 included, because the morning is read from the file. After the close the day stays until the date changes. A restart of the app empties the memory; the file gives the day back.

## What the app does by itself on a session day

| Time | What |
| --- | --- |
| 08:32:07 | asks the token service for the day's access token. Until the first one is there it asks again each minute, all day: after `no_token_yet`, and when the service cannot be reached or is down. A login in the middle of the day is thus taken within a minute. A code that another program used first, or that was sent and got no answer, waits for the next one; the third such code within 10 minutes waits 5 minutes. `rate_limited` and an answer that cannot be read are asked again after 5 minutes, `locked` after 11, because the lock lasts 10. Only `unauthorized`, `bad_request`, `not_configured` and an answer for another account are final for the day, because wrong codes lock the account |
| 09:10 to 09:14 | waits for the day's instrument lists in tickvault's folder. A list that is not there at 09:14 is downloaded from Zerodha's public address, into memory only |
| from 09:10 | opens one line for the whole app and asks for the indices and India VIX. The options of an index, 50 strikes on each side of the money, are asked for when live is turned on for it |
| in the session | opens the line again when it is silent for 5 seconds, or gives no option price for 30, after 8, 16 and 32 seconds and then each minute, at most 10 times an hour. When Zerodha refuses the token, the token service is asked every 5 minutes, and the line opens again only with another token |
| 15:45 | closes the line and forgets the token |

An app that starts later in the day does the same at its start, so each restart asks for the token once more.

## The six values

They go into the stack's own `.env`, by hand. No script reads, copies or prints them.

- Live: `/srv/dev_stack/STRATEGY_SPACE/strategy_space/.env`
- Test stack: `/srv/backup/STRATEGY_SPACE/test/env/ssp_test.env`

Set them on one stack at a time. Two stacks ask at the same second, and one of them then finds its code used.

| Name | What it is |
| --- | --- |
| `SSP_LIVE_TOKEN_URL` | the token service's address, `https://<host>.beonedge.in/api/v1/token`. Nothing else is taken, so that a slip of the pen sends the secrets to nobody |
| `SSP_LIVE_TOKEN_CF_CLIENT_ID` | the Client ID of the Cloudflare Access service token for that address |
| `SSP_LIVE_TOKEN_CF_CLIENT_SECRET` | the Client Secret of the same service token |
| `SSP_LIVE_TOKEN_TOTP_SEED` | the account's token API seed, base32 |
| `SSP_LIVE_KITE_API_KEY` | the Kite app's API key |
| `SSP_LIVE_KITE_USER_ID` | the Kite account's user id |

All six or none. With one missing or unusable nothing is fetched and nothing is connected, and the status names it, never its value. `SSP_RUNNING_DIR` and `SSP_INSTRUMENTS_DIR` are set by compose; leave them empty. The app reads the values at its start, so restart it after a change.

## The folders

Compose mounts two folders of `/srv/dev_stack/DATA_DOWNLOADER/MARKET_DATA` (`recorder_root` in `paths.json`) into the app, each read-only: `INDICES` at `/data/running/INDICES` and `_instruments` at `/data/instruments`. The folder above them holds tickvault's own state and is never mounted. A deploy, a reload and the test stack's `up` refuse to start when one is missing. Nothing here ever makes one.

## What the status says

`GET /api/v1/live/status`, for every signed-in user. The names of the settings, what the token service said and what Zerodha said of an error are for the admin alone; everybody else reads `not_set_up` or `line_lost` there.

| `state` | Meaning | What to do |
| --- | --- | --- |
| `off` | a value is missing or unusable, and tickvault's folder is not there either (`not_set_up`) | see `missing_settings` and `unusable_settings` |
| `no_session` | no session today, or `hours_unknown`: no session row is in force | Admin → Sessions, Holidays |
| `waiting` | before the first price of the day | nothing |
| `live` | prices come; `last_price.from` says from the `line` or the `file` | with `file`, `reason` says why not the line: `not_set_up` when a value is missing |
| `stopped` | no price has come for 30 seconds; `no_file` when tickvault's file is not there or stands still | look at tickvault |
| `closed` | the session has ended; live is not turned on again that day | nothing |

While `last_price.from` is `file`, `reason` says what keeps the line away: a refusal of the token service by its name, `no_list`, `line_refused` (Zerodha did not take the token) `line_lost` (it is being opened again) or `line_late` (it stands, but for 10 seconds its index or its options have not been of now, so nothing is taken from it; after 15:15, when the index stands still, this is as it should be).

`warnings` names what is worth knowing and stops nothing:

| `name` | `of` | Meaning |
| --- | --- | --- |
| `list_downloaded` | `NFO`, `NSE` or `BFO` | tickvault's list was not there at 09:14, so Zerodha's own is used |
| `list_missing` | the same | neither was to be had: the indices of that exchange have no line |
| `not_listed` | an index | the day's lists do not name it or its options |
| `too_many_instruments` | an index | its strikes would pass the 2,900 instruments the app asks for at most |
| `line_error` | Zerodha's own words | an error it sent over the line, for example a subscription it refused; for the admin alone |
| `no_holidays` | a year | an expiry lies in a year of which Admin → Holidays has no row, so the days to it are not sure |

`underlyings` lists the indices that live is on for, with the whole minutes held and the missing ones. The app turns live on by itself, every trading day, for the index that What if has a measured rule for, and makes its start ready as soon as the first minute is held. `refused` says why no picture can be drawn: `no_rule` for an index without a rule, `unread` when the evening before or the week before is not in the candle folder, `locked` for a day that is kept unseen. The app tries again every five minutes, and at once when somebody starts one.

# E34: what the engine answers to the page

The routes of [T24](market.md#t24-the-routes), each with one answer, so that the page (T26 to T31, T42, T46, T55, T58) can be written and tested before the routes stand. **Every number here is invented** for one made-up minute, 15:00 on a day before an expiry; the parts agree with each other and with nothing else. It is a first version: a field may still change until T24 is built, and the page reads all of it through one file of types.

## What holds everywhere

- Prices and money are whole paise (`_paise`), times are milliseconds (`_ts`), days are `YYYY-MM-DD`. India VIX is in hundredths (`_x100`). `iv` is the app's yearly figure as a fraction, 0.128 for 12.8%. A field ending in `_percent` is a number in percent.
- **An unknown value is `null`, and `missing` beside it holds its reason** under the field's name. A page never writes 0 for it.
- A list by the minute has one entry for each minute from `minute_ts` on, the first being the picture's own minute, the last the close.
- `version` counts the pictures of a session. Two answers with different versions never go together. `409 what_if_moved` answers a `chain` or a `reading` asked with `&version=` of a picture that is gone.
- `trusted` is `true`, `false` or `null`. `null` comes with `not_judged_yet`: the page then says that it is not tested yet.
- Lines are named `lower`, `normal`, `upper` and `added`; `real` is the day itself up to the replay's second, for `chain` and `reading`.
- `of` and `contract` are written `spot`, `atm_straddle`, `atm_iv`, `futures_gap` (the options' forward less the index, in paise), `ce:2000000`, `pe:2000000`, and for a strike or a contract of one's own `straddle:2000000` and `iv:pe:2000000`, the strike in paise. In a chart of `atm_iv` or of one contract's `iv` the values are millionths of the yearly figure, 128000 for 12.8%, so that they are whole numbers as well.

## The offer

`GET /api/v1/what-if/offer?underlying=NIFTY`

```json
{
  "underlying": "NIFTY",
  "rule": {
    "version": 1,
    "form": "invented",
    "form_words": "a sentence of the rule's own on how it moves volatility",
    "made_on": "NIFTY",
    "years": [2020, 2021, 2022, 2023, 2025, 2026],
    "bends": true
  },
  "expiry_days": ["2023-03-16"],
  "first_day": "2020-01-02",
  "days": {"minutes": ["2023-03-15", "2023-03-16"], "seconds": ["2026-08-31"]},
  "refused": [{"day": "2024-06-04", "reason": "locked"}, {"day": "2019-05-23", "reason": "before_the_rule"}],
  "starts": {"first": "09:20", "every_minutes": 1, "last": "15:29"},
  "vix_groups": [
    {"group": "calm", "below_x100": 1200, "trusted": null, "reason": "not_judged_yet"},
    {"group": "middle", "below_x100": 2000, "trusted": null, "reason": "not_judged_yet"},
    {"group": "nervous", "below_x100": null, "trusted": null, "reason": "not_judged_yet"}
  ],
  "marks": {
    "paths": null,
    "prices": null,
    "after_a_turn": null,
    "after_a_fast_move": null,
    "time_alone": [
      {"days_left": 1, "from": "09:30", "to": "12:00", "trusted": true},
      {"days_left": 1, "from": "12:00", "to": "15:30", "trusted": null}
    ]
  },
  "named_days": [{"day": "2020-03-23", "words": "the market halted"}, {"day": "2024-06-04", "words": "election count", "reason": "locked"}],
  "events_entered": {"2023": true, "2021": false},
  "watch": {"since": "2026-12-28", "days": 2, "closed_outside": 0, "starts": {
    "09:45": {
      "15_minutes": {"days": 2, "within_90": 2, "within_50": 1, "below": 0, "above": 0},
      "60_minutes": {"days": 2, "within_90": 2, "within_50": 1, "below": 0, "above": 0},
      "close": {"days": 2, "within_90": 2, "within_50": 1, "below": 0, "above": 0}
    }
  }, "straddle_band": {"last_days": 20, "after_each_day": [
    {"day": "2026-12-28", "counted": 1, "inside": 1, "warns": false},
    {"day": "2026-12-29", "counted": 2, "inside": 1, "warns": false}
  ]}},
  "spreads": {"days": {"fast_fall": 2, "fast_rise": 3}},
  "lot_sizes": [{"from": "2021-07-01", "units": 50}],
  "notes": [{"about": "far_options", "days_left": [0, 1], "words": "a sentence of the operator's own"}]
}
```

- `expiry_days` are the held days that are an expiry.
- A day in neither list of `days` is not held; one in `refused` is held and cannot be started, with the reason: `before_the_rule`, `locked`, `other_expiry`, `unread`.
- `watch` counts how the days since then went, under this rule's version ([T25](market.md)): `days` and `closed_outside` for the close from 09:45, `starts` for each start and end. With no day counted, `reason` is `not_opened_yet`, or `unread` when the file cannot be read.
- `watch.straddle_band` counts [the straddle's band](market.md#the-straddles-band-day-by-day) under the same version: after each counted day, how many are counted, at most `last_days`, how many of them lie inside, and `warns`, which is where the engine says that the line stands. The page takes the last entry before the day on the screen and has no number of its own; the line stands only when that day has 0 or 1 day left. `reason` is `unread` when the file cannot be read.
- `rule` is `null` when nothing can be drawn; the page then offers no start. `missing.rule` says why: `no_rule` where none is installed, `no_past` where the table of past minutes lacks a year or no scan has gone through it yet.
- `marks` are the tests that stand in the plan: `null` while a test has not been judged.
- `notes` are what the operator has laid beside the rule in `notes.json`, a file that is never in the repository: `{"underlying": "NIFTY", "method": …, "notes": […]}`, the `method` as in `answered.json`. `about` is `paths`, `straddle`, `near_options` or `far_options` (a strike 1.5% or further from the one at the money at the picture's minute **[p]**); `days_left` names the days it holds on, `null` for all. At most 12, each of 1 to 240 letters. Notes on another form of the paths or another rule, no file and a file that cannot be read are an empty list, the last with a warning in the server's log.

## A start, and changing it

`PUT /api/v1/replays/{id}/what-if`, with a seed or none, and one more line or none:

```json
{"seed": 417, "line": {"kind": "target", "level_paise": 2005000, "at_ts": 1678873800000}}
```

The four kinds of a line are `{"kind":"ordinary","which":7}` (1, 3, 5, 7 or 9: the tenths, for the path that closes 200th, 600th, 1,000th, 1,400th or 1,800th of 2,000), `{"kind":"target","level_paise":2005000,"at_ts":…}`, `{"kind":"move","percent":1.5}` and `{"kind":"day","date":"2020-03-23","sized":true,"gap":false}`. `200`:

```json
{
  "version": 1,
  "seed": 417,
  "rule_version": 1,
  "line": {"kind": "target", "level_paise": 2005000, "at_ts": 1678873800000},
  "line_reached_by_paths": 212,
  "start_ts": 1678872600000,
  "minute_ts": 1678872600000,
  "day": "2023-03-15",
  "expiry": "2023-03-16",
  "days_left": 1,
  "closes_ts": 1678874400000,
  "vix_x100": 1372,
  "vix_group": {"group": "middle", "trusted": null, "reason": "not_judged_yet"},
  "recorded_evening": null,
  "past_days": {"alike": 151, "by_run": [{"from_ts": 1678872600000, "to_ts": 1678874400000, "days": 149, "different": 118}], "few": false},
  "events": [{"day": "2023-03-15", "kind": "results", "words": "made up for this example"}],
  "strikes": {"at_the_money_paise": 2000000, "step_paise": 5000, "lowest_traded_paise": 1940000, "highest_traded_paise": 2060000},
  "rests_on": {
    "days": 700,
    "numbers": [
      {"name": "follows_a_fall", "value": 0.5, "from": 0.4, "to": 0.6},
      {"name": "follows_a_rise", "value": 0.5, "from": 0.4, "to": 0.6},
      {"name": "with_the_clock", "value": 0.5, "from": 0.4, "to": 0.6},
      {"name": "by_itself_an_hour", "value": 0.5, "from": 0.4, "to": 0.6}
    ]
  },
  "warnings": ["not_judged_yet"]
}
```

- `recorded_evening` is the day before as a date where its index and India VIX were read from the recorder's own day, because its candles are not there yet, and `null` where the candles were read.
- `line_reached_by_paths` is how many drawn paths come as near on their own; under 20 the page says that the line is pushed.
- `warnings` are among `not_judged_yet`, `group_not_trusted`, `few_days`, `few_fast_days`, `budget_day`, `rbi_day`, `election_day`, `events_not_entered`, `last_hour_of_expiry`, `last_half_hour_of_expiry`, `monthly_expiry` (its last half hour moves further than the paths know, until [T49](market.md#t49-the-last-half-hour-of-a-monthly-expiry-day) has passed), `line_is_pushed`, `named_day`.

A refusal is `422`:

```json
{"error": {"code": "what_if_refused", "message": "2024-06-04 is kept unseen until the tool has been tested on it", "details": [{"code": "locked", "words": "2024-06-04 is kept unseen until the tool has been tested on it"}]}}
```

Its reasons: `locked`, `before_the_rule`, `other_expiry`, `no_rule`, `no_past`, `unread`, `no_smile`, `no_index`, `too_late`, `minutes_missing` (more than a tenth of the day's minutes so far, or of its last hour's), `line_out_of_reach`, `day_after_the_start`, `too_early` (before the fifth minute after the open has ended, 09:20: the option prices of past days begin there, and the words name the minute). `409 conflict` answers a replay with a strategy or orders. `DELETE` on the same address answers `204`. A refused seed or line leaves the what-if before it as it was, with its kept picture, its first outline and the trace of an hour ago, under a new version and drawn anew only when the minute has gone on. The others, one line each:

- `few_past_days`: fewer than 100 past days alike to draw a run from, so there is no picture.
- `no_past_run`: no past day holds the minutes that are to be drawn.
- `no_vix`: India VIX is not known at the minute.
- `no_chain`: the day has no option prices at the minute.
- `no_minute`: a live day of which no minute is held yet, though a start could be made by now.
- `another_day`: the prices are of another day than the start.
- `not_drawn`: the drawing itself failed.

`past_days.alike` counts the past days with as much time left and a near India VIX: from them comes volatility's own part. `by_run[].days` are those the index of that run may be drawn from; where any past day may lend its index they are many more. `by_run[].different` is how many past days, drawn equally often, would say as much as those the paths really took for that run: one over the chance that two paths took the same day. It is `null` where no two did. `past_days.few` is a warning and no refusal: true when a single run rests on fewer than 140 past days. In `missing`, `halted` says that trading would have been halted by then, so the line has no price there, and `not_measured_so_far_ahead` that the rule was not measured for a time so far off. On `line=real` a price is the one that traded, so `not_traded` stands where none did in that minute, and `not_reached_yet` where the replay has not come so far; of the chain it stands under `strikes`. `range` says `it_traded` there. A line's `theta_next_hour_paise` is `null` with `past_the_expiry` where the next 60 minutes of trading go beyond the settlement.

## What `state` says

The replay's `state` message gains `what_if`, `null` without one. A new `version` is the sign to ask for the picture. On a day of candles:

```json
{"what_if": {"version": 3, "minute_ts": 1678872720000, "left_out": 0, "waiting": false, "refused": null, "near": null}}
```

On a day by the second, where the real price stands among the paths at this second:

```json
{
  "what_if": {
    "version": 3,
    "minute_ts": 1678872720000,
    "left_out": 12,
    "waiting": false,
    "refused": null,
    "near": {"ts": 1678872740000, "below": 80, "path": 1204}
  }
}
```

`waiting` is `true` while two others are being drawn. A minute that cannot be drawn; the picture before it stands:

```json
{
  "what_if": {
    "version": 3,
    "minute_ts": 1678872780000,
    "left_out": 0,
    "waiting": false,
    "refused": {"reason": "no_smile", "ts": 1678872780000},
    "near": null
  }
}
```

## The running day

(PRJ-29 to PRJ-31, T71 to T74.) Written by the page's builder before the server part stood, for its builder to follow; the numbers are invented like all others here. **No route here opens or closes the line to the exchange,** and none of them can send an order.

### Where the live data stands

`GET /api/v1/live/status`, for every signed-in user. The page asks every 5 seconds while it shows live data, every 30 seconds otherwise:

```json
{
  "now_ts": 1798432030000,
  "date": "2026-12-28",
  "state": "live",
  "opens_ts": 1798429500000,
  "closes_ts": 1798452000000,
  "missing_settings": [],
  "unusable_settings": [],
  "waiting_for": null,
  "expected_ts": null,
  "reason": null,
  "since_ts": 1798429202000,
  "last_price": {"ts": 1798432028000, "from": "line"},
  "underlyings": [
    {"underlying": "NIFTY", "expiry": "2026-12-29", "minutes": 42, "missing_minutes": [], "refused": null},
    {"underlying": "SENSEX", "expiry": "2026-12-31", "minutes": 40, "missing_minutes": [1798430460000, 1798430520000], "refused": null},
    {"underlying": "BANKNIFTY", "expiry": "2026-12-29", "minutes": 42, "missing_minutes": [], "refused": "other_expiry"}
  ],
  "snapshots": [],
  "warnings": []
}
```

Every field is always there. `date` is today in India, `opens_ts` and `closes_ts` are `null` on a day without a session. `state` is one of six:

| `state` | When | What else is said |
| --- | --- | --- |
| `off` | a setting is missing or cannot be used, and the recorder's folder is not there either | `missing_settings`, the names alone, `["SSP_LIVE_TOKEN_URL"]`; `unusable_settings`, `[{"name": "SSP_LIVE_TOKEN_TOTP_SEED", "why": "it is not base32"}]`; never a value; and `reason`: `not_set_up` |
| `no_session` | no exchange holds a session today, or its hours are not known | `reason`: `no_session` or `hours_unknown` |
| `waiting` | before the first price of the day, and after it while the line is being opened again and the file does not deliver either | `waiting_for`: `token`, `list`, `line` or `open`; `expected_ts`, when it is due, or `null`; `reason`, why the last try failed, or `null`. After the first price it is `line` with the reason `line_lost`, or `token` with `line_refused` while another token is asked for, and `last_price` keeps the last one there was |
| `live` | prices come, from the line or from the recorder's file | `since_ts`, `last_price` with `from`: `line` or `file`; `reason`, why the line does not deliver, while they come from the file: `not_set_up` where a setting is missing or cannot be used, and the two lists of settings then name which |
| `stopped` | neither delivers any more today | `reason`; `last_price`, the last one there was |
| `closed` | the session has ended | `closes_ts`; not live again before the next session's day |

- `reason` is a name: those of the token's service as the server has them (`no_token_yet`, `code_already_used`, `unauthorized`, `locked`, `rate_limited`, `not_configured`, `bad_request`, `unreadable_answer`, `another_account`, `unreached`, `unknown`), `not_set_up`, `no_list`, `line_refused`, `line_lost`, `line_late` (the line stands, but for 10 seconds its index or its options have not been of now, so the prices come from the file; from 15:15 on, when the index stands still, that is the usual case), `no_file`. The page has words for each and writes one it does not know as it comes. It shows the names of settings to an admin alone.
- **The admin reads more than the others.** For everybody else `missing_settings` and `unusable_settings` are empty, a reason of the token's service is told as `line_lost`, and `warnings` leaves out `line_error`. `state`, the times and all other fields are the same for all.
- `underlyings` are the indices that live data is kept for, empty before the lists are read. `minutes` counts the whole minutes held, `missing_minutes` names those that ended without a price from either source. `refused` is a reason of [the offer](#the-offer) when no picture can be drawn for it.
- `warnings` names what is worth knowing and stops nothing, `[{"name": "list_downloaded", "of": "NFO"}]`, in the order of the names, each once a day, empty again on the next day:

| `name` | `of` | Meaning |
| --- | --- | --- |
| `list_downloaded` | `NFO`, `NSE` or `BFO` | the recorder's list of the day was not there a minute before the open, so the broker's public one is used |
| `list_missing` | the same | neither was to be had: the indices of that exchange have no line, and their day comes from the file |
| `not_listed` | an index | the day's lists do not name it or its options, so it has no line |
| `too_many_instruments` | an index | its options would pass the 2,900 instruments that the app asks for at most |
| `line_error` | the broker's own words, 200 letters at most | it sent an error over the line, for example a subscription it refused. For the admin alone |
| `no_holidays` | a year | an expiry lies in a year of which the holidays are not entered, so the days to it are not sure |

- `snapshots` holds the last picture of the last live day for each underlying that had one, whatever the state, also after a restart of the app, until a newer live day has a picture of its own:

```json
{
  "snapshots": [
    {"underlying": "NIFTY", "date": "2026-12-28", "minute_ts": 1798451940000, "archive": null},
    {"underlying": "SENSEX", "date": "2026-12-28", "minute_ts": 1798451940000, "archive": {"minutes_compared": 375, "minutes_differ": 2, "prices": {"same": 41210, "within_one_tick": 6, "within_five_ticks": 2, "beyond": 1, "on_one_side_only": 0, "largest": {"of": "call", "strike_paise": 8250000, "minute_ts": 1798440120000, "live_x100": 10150, "archive_x100": 10190}}}}
  ]
}
```

`archive` is `null` until the archive holds the day's compressed file. Then it says how many of the minutes that live used differ from the archived ones, and `prices` by how much: how many prices are the same, lie within one tick of 5 paise, within five ticks or beyond, how many only one side has, and the largest difference with its name, its minute and both prices in hundredths. After a restart the prices that live used are read from the recorder's folder, and a minute whose prices are not those that were used is not counted. Where that folder is gone, `prices` is told if no minute differs, since every price is then the archive's own, and is `null` otherwise.

### The chain of the market now

(T89.) `GET /api/v1/live/chain?underlying=NIFTY`, for every signed-in user, needs no session and no picture. The page asks every second while the tab shows it, every 10 seconds once the prices are more than a minute old:

```json
{
  "underlying": "NIFTY",
  "now_ts": 1798432030000,
  "ts": 1798432030000,
  "from": "line",
  "expiry": "2026-12-29",
  "index_paise": 2601235,
  "vix_x100": 1250,
  "at_the_money_paise": 2600000,
  "strikes": [
    {
      "strike_paise": 2600000,
      "ce": {"price_paise": 9950, "heard_ts": 1798432029000, "missing": null},
      "pe": {"price_paise": null, "heard_ts": 1798432029000, "missing": "not_traded_today"}
    }
  ]
}
```

- `strikes` are those that are followed: the nearest expiry, 50 on each side of the money. A side that is not listed is `null`.
- `ts` is the newest second that the source has given; `now_ts` less `ts` is how old the whole chain is. Nothing is carried on: the page says when the prices stopped.
- `from` is `line`, or `file` where the recorder's file is more than 5 seconds ahead of the line. The file does not say how old each price is, so `heard_ts` is `null` there.
- `heard_ts` is the second the exchange last said anything of that option. `missing`: `not_traded_today`, where a last price could only be of another day, or `no_price_yet`.
- Before the first price `ts`, `from`, `expiry`, the index and India VIX are `null` and `strikes` is empty. What is no index is `404`.

### A what-if on the running day

It is a replay like any other, so that every route above answers for it under its id. `POST /api/v1/replays`:

```json
{"date": "2026-12-28", "underlying": "NIFTY", "source": "live"}
```

```json
{
  "replay_id": "4b0a3c52-6a51-4a0e-9a0c-0c1d7f3a2b10",
  "grid": {"first_ts": 1798429500000, "last_ts": 1798452000000, "seconds": 22500, "gaps": [], "step_seconds": 60},
  "chain": {"expiry": "2026-12-29", "strikes": [2595000, 2600000, 2605000]},
  "source": "live",
  "live": {"snapshot": false, "what_if": null}
}
```

- `date` is today while the state is `live` or `stopped`, or the day of a snapshot. `live.what_if` is the answer of [a start](#a-start-and-changing-it) when there is one already: for a snapshot always, and for today when the caller's own live what-if still runs. **That one is answered again under its own id,** so a page that is loaded anew keeps the picture that its paths are ranked from. Where it is `null` the page sends `PUT …/what-if` with `{}`, and the first picture is that of the newest whole minute.
- It cannot be opened: `409 live_not_open`, with the state as the code of `details`. Before 09:20 the `PUT` answers `422 what_if_refused` with `too_early`, as on a past day, and nothing is set, so it is sent again at 09:20. A replay whose clock goes back before it names `too_early` in the `refused` of its state. After that, while no whole minute is held, it is `no_minute`.
- **It follows the market by itself.** `control` answers `409 live_has_no_clock`; an order, a strategy or an alert is refused as on every replay with a what-if.
- Its stream's `state` has the newest second as `ts`, `playing` `true`, `speed` 1. A new `what_if.version` comes once a minute, 2 seconds or so after the minute has ended, and never more often, but for an added line, which is worked out from the paths that stand. A new seed is `409 live_has_no_clock` too: the next minute draws anew in any case.
- `series` answers the day as far as it has gone. A minute without a price is left out of it. The page asks again when a minute has ended.
- **At the close** the last picture stands, `playing` turns `false`, and nothing is drawn after it. The session is then the snapshot: `picture`, `chain` and `reading` go on answering, `PUT …/what-if` and `PUT …/what-if/kept` answer `409 live_not_open`.

As the server has it (T72), beyond what stands above:

- A new session answers `201`, the caller's own running one `200` with the same fields. `chain` is `null` until a whole minute is held; the answer waits for the first one only when one should be there.
- Live is turned on by the server itself on every session day for the index that a rule is installed for, so `underlyings` names it before anybody asks. Its `refused` says why no start can be made, `no_rule` for every other index. A picture is drawn only while a session is open, once a minute, however many look.
- The seed is one of the index and the day, the same for everybody and for the whole day. A `seed` in the `PUT` is taken when it is that one, so a line can be sent with the seed that the page holds; any other is `409 live_has_no_clock`.
- An added line, or taking it off, keeps `start_ts` and the kept picture. The same line sent again draws nothing and answers the version that stands.
- "The close" is that of the cash session, the grid's `last_ts`. From then on `playing` is `false`, and a new start, a kept picture and another `POST` than for one's own session answer `409 live_not_open` with `closed` in `details`, while the status can still say `live` until the options close.
- The last minute drawn ends two minutes before that close: with a close at 15:30, the one of 15:28. A first `PUT` after it answers `422 what_if_refused` with `too_late`.
- `ts` is the newest second that either source has given, with its index and India VIX, and `near` says where that second stands among the paths, as on a day by the second. It moves about once a second; the picture stands until the next whole minute.
- While the status waits for the line to be opened again, a day that is held is opened like a live one.
- A session that nobody has asked or listened to for 30 minutes ends, and its id is `404`.
- **A restart of the app** ends every session. The last picture is drawn again from the prices on disk with the same seed; added lines and the pictures that people kept are lost, and the paths are then ranked from that last picture.
- **A snapshot** is there from the first picture of a day on, for each index that somebody looked at, and the newest picture takes the place of the one before. It is opened when its day cannot be followed: after the cash close, on a later day, or after a restart. A day that ran live is no locked day (ENG-50), so after its close it is also offered and started like any past day: by the second as soon as the archive holds it, by the minute once its candles do. The answer comes when the picture has been drawn again, with `snapshot` `true`, `start_ts` and `minute_ts` both its minute, and the day's prices to its close behind it.
- `archive.minutes_compared` counts the minutes that were held up to the last picture, `minutes_differ` those of them whose prices are not the archive's, to the paisa: the index, India VIX and every option. The app looks for the archived day once a minute.

## The picture

`GET /api/v1/replays/{id}/what-if/picture?of=spot,atm_straddle`, at most 8 at once; a view with more asks twice, and never shows two versions beside each other:

```json
{
  "version": 1,
  "minute_ts": 1678872600000,
  "closes_ts": 1678874400000,
  "step_ms": 60000,
  "minutes": 31,
  "paths": 2000,
  "charts": [
    {
      "of": "spot",
      "edges": {
        "lower": [2000455, 1998665, 1997920, 1997350, 1996870, 1996450, 1996065, 1995715, 1995385, 1995080, 1994790, 1994510, 1994245, 1993995, 1993750, 1993515, 1993285, 1993065, 1992850, 1992645, 1992440, 1992245, 1992050, 1991860, 1991675, 1991495, 1991320, 1991145, 1990975, 1990805, 1990640],
        "upper": [2000455, 2002285, 2003045, 2003625, 2004115, 2004550, 2004940, 2005300, 2005630, 2005945, 2006245, 2006525, 2006795, 2007055, 2007305, 2007545, 2007775, 2008000, 2008220, 2008435, 2008640, 2008845, 2009040, 2009235, 2009420, 2009605, 2009790, 2009965, 2010140, 2010310, 2010480]
      },
      "bands": {
        "nine_in_ten": {"lower": [2000455, 1999215, 1998700, 1998305, 1997970, 1997680, 1997415, 1997170, 1996940, 1996730, 1996530, 1996335, 1996155, 1995980, 1995810, 1995645, 1995485, 1995335, 1995185, 1995045, 1994900, 1994765, 1994630, 1994500, 1994370, 1994250, 1994125, 1994005, 1993885, 1993770, 1993655], "upper": [2000455, 2001750, 2002285, 2002695, 2003040, 2003350, 2003625, 2003880, 2004115, 2004335, 2004550, 2004745, 2004940, 2005120, 2005300, 2005470, 2005630, 2005790, 2005945, 2006095, 2006240, 2006385, 2006525, 2006660, 2006795, 2006925, 2007055, 2007180, 2007300, 2007420, 2007545]},
        "half": {"lower": [2000455, 1999950, 1999735, 1999575, 1999440, 1999320, 1999210, 1999115, 1999020, 1998935, 1998850, 1998770, 1998695, 1998625, 1998555, 1998490, 1998425, 1998360, 1998300, 1998240, 1998185, 1998130, 1998075, 1998020, 1997970, 1997920, 1997870, 1997820, 1997770, 1997720, 1997675], "upper": [2000455, 2001035, 2001275, 2001460, 2001610, 2001750, 2001875, 2001990, 2002090, 2002195, 2002285, 2002375, 2002460, 2002545, 2002620, 2002700, 2002770, 2002840, 2002910, 2002980, 2003045, 2003110, 2003170, 2003230, 2003290, 2003350, 2003410, 2003465, 2003520, 2003570, 2003625]}
      },
      "middle": [2000455, 2000500, 2000515, 2000530, 2000540, 2000550, 2000560, 2000570, 2000575, 2000585, 2000590, 2000595, 2000605, 2000610, 2000615, 2000620, 2000625, 2000630, 2000635, 2000640, 2000645, 2000650, 2000655, 2000660, 2000665, 2000670, 2000675, 2000680, 2000680, 2000685, 2000690],
      "lines": [
        {
          "line": "lower",
          "values": [2000455, 1998645, 1997820, 1997190, 1996690, 1996290, 1995970, 1995720, 1995520, 1995355, 1995210, 1995075, 1994930, 1994775, 1994595, 1994395, 1994170, 1993930, 1993680, 1993425, 1993175, 1992935, 1992710, 1992505, 1992325, 1992160, 1992010, 1991875, 1991740, 1991610, 1991470]
        },
        {
          "line": "normal",
          "values": [2000455, 2000725, 2000890, 2001010, 2001095, 2001140, 2001155, 2001140, 2001100, 2001050, 2000990, 2000940, 2000895, 2000870, 2000860, 2000870, 2000900, 2000945, 2001000, 2001065, 2001125, 2001180, 2001230, 2001265, 2001290, 2001305, 2001315, 2001315, 2001315, 2001315, 2001320]
        },
        {
          "line": "upper",
          "values": [2000455, 2002335, 2003210, 2003875, 2004400, 2004810, 2005120, 2005350, 2005515, 2005645, 2005745, 2005845, 2005955, 2006090, 2006255, 2006455, 2006680, 2006935, 2007205, 2007485, 2007760, 2008020, 2008260, 2008475, 2008665, 2008830, 2008975, 2009105, 2009230, 2009355, 2009490]
        },
        {
          "line": "added",
          "values": [2000455, 2000880, 2001265, 2001605, 2001885, 2002115, 2002295, 2002440, 2002555, 2002665, 2002775, 2002905, 2003060, 2003240, 2003455, 2003695, 2003950, 2004220, 2004490, 2004755, 2005000, 2004970, 2004925, 2004850, 2004735, 2004575, 2004365, 2004110, 2003815, 2003490, 2003150]
        }
      ],
      "ranked": null,
      "grid": {
        "from": 1990125,
        "step": 2580,
        "counts": [
          [0, 0, 0, 0, 2000, 0, 0, 0],
          [0, 0, 0, 932, 1058, 0, 0, 0],
          [0, 0, 4, 951, 1030, 5, 0, 0],
          [0, 0, 24, 939, 998, 29, 0, 0],
          [0, 0, 59, 907, 956, 68, 0, 0],
          [0, 1, 97, 869, 911, 111, 1, 0],
          [0, 3, 133, 831, 869, 150, 4, 0],
          [0, 7, 165, 796, 829, 185, 8, 0],
          [0, 12, 193, 764, 793, 213, 15, 0],
          [0, 19, 216, 735, 761, 237, 22, 0],
          [1, 26, 234, 708, 733, 257, 30, 1],
          [1, 34, 251, 684, 707, 272, 39, 2],
          [2, 43, 263, 662, 684, 285, 48, 3],
          [4, 51, 274, 642, 660, 296, 58, 5],
          [5, 59, 282, 623, 644, 304, 67, 6],
          [7, 67, 289, 606, 625, 311, 76, 9],
          [9, 75, 295, 591, 609, 316, 84, 11],
          [12, 83, 300, 577, 592, 320, 92, 14],
          [14, 90, 304, 563, 579, 323, 100, 17],
          [17, 97, 306, 551, 566, 326, 107, 20],
          [20, 103, 309, 539, 554, 328, 114, 23],
          [23, 109, 310, 528, 543, 330, 121, 26],
          [26, 115, 312, 518, 533, 330, 127, 29],
          [29, 121, 313, 509, 522, 331, 132, 33],
          [32, 126, 314, 500, 513, 331, 138, 36],
          [35, 131, 314, 492, 504, 331, 143, 40],
          [38, 135, 314, 484, 497, 332, 147, 43],
          [41, 139, 315, 477, 489, 331, 152, 46],
          [44, 143, 315, 470, 481, 331, 156, 50],
          [47, 147, 315, 463, 475, 330, 160, 53],
          [50, 151, 314, 457, 469, 330, 163, 56]
        ],
        "beyond": [
          [0, 0],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5]
        ]
      },
      "beyond_traded_strikes": false,
      "without_a_price": 0,
      "pivots": {
        "session": "2023-03-14",
        "levels": [
          {"name": "central_lower", "paise": 1998200, "passed": false, "reached_by": null},
          {"name": "central_upper", "paise": 1998560, "passed": false, "reached_by": null},
          {"name": "S3", "paise": 1974810, "passed": false, "reached_by": null},
          {"name": "S2", "paise": 1982545, "passed": false, "reached_by": null},
          {"name": "S1", "paise": 1990645, "passed": false, "reached_by": null},
          {"name": "low", "paise": 1990285, "passed": false, "reached_by": null},
          {"name": "close", "paise": 1998740, "passed": false, "reached_by": null},
          {"name": "P", "paise": 1998380, "passed": false, "reached_by": null},
          {"name": "high", "paise": 2006120, "passed": false, "reached_by": null},
          {"name": "R1", "paise": 2006480, "passed": false, "reached_by": null},
          {"name": "R2", "paise": 2014215, "passed": false, "reached_by": null},
          {"name": "R3", "paise": 2022315, "passed": false, "reached_by": null}
        ],
        "missing": {"reached_by": "paths_not_judged_yet"}
      },
      "missing": {},
      "held_strike_paise": 2000000,
      "tables": [
        {
          "line": "lower",
          "start_paise": 2000455,
          "close_paise": 1991470,
          "change_percent": -0.45,
          "lowest": {"paise": 1991470, "ts": 1678874400000},
          "highest": {"paise": 2000455, "ts": 1678872600000},
          "largest_within_an_hour_paise": -8985,
          "straddle": {
            "start_paise": 13375,
            "close_paise": 14600,
            "lowest": {"paise": 13375, "ts": 1678872600000},
            "highest": {"paise": 14600, "ts": 1678874400000}
          }
        },
        {
          "line": "normal",
          "start_paise": 2000455,
          "close_paise": 2001320,
          "change_percent": 0.04,
          "lowest": {"paise": 2000455, "ts": 1678872600000},
          "highest": {"paise": 2001320, "ts": 1678874400000},
          "largest_within_an_hour_paise": 865,
          "straddle": {
            "start_paise": 13375,
            "close_paise": 12910,
            "lowest": {"paise": 12910, "ts": 1678874400000},
            "highest": {"paise": 13375, "ts": 1678872600000}
          }
        },
        {
          "line": "upper",
          "start_paise": 2000455,
          "close_paise": 2009490,
          "change_percent": 0.45,
          "lowest": {"paise": 2000455, "ts": 1678872600000},
          "highest": {"paise": 2009490, "ts": 1678874400000},
          "largest_within_an_hour_paise": 9035,
          "straddle": {
            "start_paise": 13375,
            "close_paise": 15060,
            "lowest": {"paise": 13375, "ts": 1678872600000},
            "highest": {"paise": 15060, "ts": 1678874400000}
          }
        },
        {
          "line": "added",
          "start_paise": 2000455,
          "close_paise": 2003150,
          "change_percent": 0.13,
          "lowest": {"paise": 2000455, "ts": 1678872600000},
          "highest": {"paise": 2005000, "ts": 1678873800000},
          "largest_within_an_hour_paise": 4545,
          "straddle": {
            "start_paise": 13375,
            "close_paise": 13120,
            "lowest": {"paise": 13120, "ts": 1678874400000},
            "highest": {"paise": 13660, "ts": 1678873800000}
          }
        }
      ]
    },
    {
      "of": "atm_straddle",
      "edges": {
        "lower": [13375, 13360, 13345, 13330, 13310, 13300, 13280, 13270, 13245, 13235, 13220, 13195, 13185, 13170, 13145, 13130, 13115, 13100, 13085, 13070, 13045, 13030, 13015, 13000, 12985, 12970, 12945, 12930, 12910, 12895, 12880],
        "upper": [13375, 13485, 13565, 13645, 13725, 13800, 13870, 13940, 14010, 14085, 14155, 14225, 14295, 14365, 14435, 14505, 14565, 14640, 14710, 14775, 14840, 14915, 14980, 15045, 15110, 15185, 15250, 15315, 15390, 15450, 15520]
      },
      "bands": {
        "nine_in_ten": {"lower": [13375, 13365, 13355, 13350, 13345, 13340, 13330, 13330, 13320, 13320, 13315, 13300, 13300, 13295, 13280, 13275, 13270, 13265, 13265, 13260, 13245, 13240, 13235, 13230, 13230, 13225, 13210, 13205, 13200, 13195, 13190], "upper": [13375, 13450, 13510, 13575, 13635, 13690, 13745, 13800, 13855, 13910, 13970, 14020, 14075, 14130, 14185, 14240, 14290, 14345, 14400, 14450, 14500, 14560, 14610, 14665, 14715, 14775, 14825, 14875, 14935, 14985, 15040]},
        "half": {"lower": [13375, 13370, 13375, 13380, 13385, 13400, 13400, 13415, 13415, 13430, 13435, 13435, 13450, 13455, 13460, 13470, 13480, 13490, 13500, 13510, 13515, 13525, 13535, 13540, 13555, 13560, 13565, 13575, 13580, 13595, 13605], "upper": [13375, 13410, 13440, 13475, 13510, 13550, 13575, 13615, 13645, 13680, 13720, 13745, 13785, 13815, 13845, 13880, 13920, 13950, 13990, 14020, 14050, 14090, 14120, 14155, 14195, 14225, 14255, 14290, 14325, 14360, 14395]}
      },
      "middle": [13375, 13375, 13385, 13405, 13420, 13440, 13450, 13475, 13490, 13510, 13530, 13540, 13565, 13580, 13595, 13615, 13640, 13655, 13680, 13695, 13715, 13735, 13755, 13775, 13800, 13815, 13830, 13850, 13870, 13895, 13915],
      "lines": [
        {
          "line": "lower",
          "values": [13375, 13395, 13440, 13500, 13560, 13610, 13650, 13680, 13700, 13725, 13740, 13755, 13770, 13795, 13825, 13855, 13900, 13960, 14010, 14075, 14135, 14205, 14260, 14315, 14365, 14410, 14450, 14485, 14530, 14560, 14600]
        },
        {
          "line": "normal",
          "values": [13375, 13375, 13360, 13350, 13335, 13320, 13305, 13290, 13270, 13250, 13230, 13210, 13195, 13180, 13160, 13140, 13130, 13115, 13100, 13085, 13075, 13060, 13040, 13025, 13010, 12995, 12985, 12965, 12945, 12935, 12910]
        },
        {
          "line": "upper",
          "values": [13375, 13495, 13590, 13695, 13780, 13850, 13910, 13950, 13985, 13995, 14015, 14025, 14035, 14060, 14095, 14135, 14190, 14265, 14335, 14415, 14500, 14590, 14660, 14735, 14795, 14850, 14895, 14935, 14970, 15015, 15060]
        },
        {
          "line": "added",
          "values": [13375, 13380, 13385, 13385, 13395, 13405, 13405, 13410, 13405, 13405, 13395, 13405, 13410, 13420, 13435, 13465, 13490, 13530, 13570, 13615, 13660, 13640, 13605, 13570, 13535, 13475, 13415, 13350, 13275, 13190, 13120]
        }
      ],
      "ranked": null,
      "grid": {
        "from": 12815,
        "step": 345,
        "counts": [
          [0, 2000, 0, 0, 0, 0, 0, 0],
          [0, 1990, 0, 0, 0, 0, 0, 0],
          [0, 1989, 1, 0, 0, 0, 0, 0],
          [0, 1560, 430, 0, 0, 0, 0, 0],
          [0, 737, 1253, 0, 0, 0, 0, 0],
          [0, 421, 1569, 0, 0, 0, 0, 0],
          [0, 371, 1614, 5, 0, 0, 0, 0],
          [0, 322, 1638, 30, 0, 0, 0, 0],
          [0, 337, 1557, 96, 0, 0, 0, 0],
          [1, 306, 1469, 214, 0, 0, 0, 0],
          [3, 292, 1346, 345, 4, 0, 0, 0],
          [6, 295, 1212, 461, 16, 0, 0, 0],
          [8, 272, 1101, 571, 38, 0, 0, 0],
          [11, 259, 995, 651, 73, 1, 0, 0],
          [16, 258, 903, 692, 117, 4, 0, 0],
          [19, 245, 824, 724, 168, 10, 0, 0],
          [22, 237, 764, 735, 214, 18, 0, 0],
          [25, 225, 693, 741, 271, 34, 1, 0],
          [28, 215, 639, 731, 320, 54, 3, 0],
          [30, 208, 594, 717, 359, 76, 6, 0],
          [35, 207, 558, 691, 388, 100, 11, 0],
          [37, 197, 516, 668, 420, 131, 20, 1],
          [39, 191, 485, 645, 441, 158, 29, 2],
          [41, 185, 457, 620, 457, 185, 41, 4],
          [42, 179, 431, 597, 468, 211, 54, 8],
          [44, 172, 404, 571, 476, 239, 72, 12],
          [47, 171, 386, 548, 475, 258, 87, 18],
          [48, 166, 368, 526, 475, 278, 104, 25],
          [50, 162, 349, 502, 472, 297, 124, 34],
          [51, 158, 335, 484, 469, 311, 140, 42],
          [51, 154, 320, 461, 468, 325, 158, 53]
        ],
        "beyond": [
          [0, 0],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5],
          [5, 5]
        ]
      },
      "beyond_traded_strikes": false,
      "without_a_price": 0,
      "pivots": null,
      "missing": {}
    }
  ],
  "first": {
    "minute_ts": 1678872600000,
    "lower": [2000455, 1998665, 1997920, 1997350, 1996870, 1996450, 1996065, 1995715, 1995385, 1995080, 1994790, 1994510, 1994245, 1993995, 1993750, 1993515, 1993285, 1993065, 1992850, 1992645, 1992440, 1992245, 1992050, 1991860, 1991675, 1991495, 1991320, 1991145, 1990975, 1990805, 1990640],
    "upper": [2000455, 2002285, 2003045, 2003625, 2004115, 2004550, 2004940, 2005300, 2005630, 2005945, 2006245, 2006525, 2006795, 2007055, 2007305, 2007545, 2007775, 2008000, 2008220, 2008435, 2008640, 2008845, 2009040, 2009235, 2009420, 2009605, 2009790, 2009965, 2010140, 2010310, 2010480]
  },
  "ago": {"after_ms": 3600000, "from_ts": null, "lower": [], "upper": []},
  "expected": {"options_average_percent": 0.41, "paths_average_percent": 0.43, "further_apart_than_95_of_100_days": false},
  "halted": {"paths": 0, "from_ts": null},
  "ranked": null,
  "turns": {
    "until_ts": 1678873500000,
    "least_leg_percent": 0.65,
    "on_the_paths": {
      "down_and_up": {"count": 3, "of": 2000, "turn_ts": null},
      "up_and_down": {"count": 5, "of": 2000, "turn_ts": null},
      "either_way": 8
    },
    "on_past_days": {"down_and_up": {"count": 0, "of": 151}, "up_and_down": {"count": 1, "of": 151}, "either_way": 1},
    "moves_beside_a_usual_day": {"on_the_paths": 0.9, "on_past_days": 0.7},
    "premiums": null,
    "missing": {"premiums": "after_a_turn_not_passed", "turn_ts": "fewer_than_100_paths"}
  }
}
```

- `grid`: `counts` has one row for each minute, from the lowest step up; **160 steps, shortened to 8 here.** The step's lower end is `from + step × its number`. `beyond` counts the paths under and over the grid. Each row with its two adds up to `paths` less those without a price.
- `lines` keeps its order; the fourth entry is `null` without an added line. A `null` inside `values` is a minute after a halt.
- `edges.lower` and `edges.upper` are the 20th path from below and from above **at that minute**, `middle` the middle one. They are no path. `bands` holds, by the same counting, the levels between which 90 of 100 paths and half of them stand at that minute.
- **`atm_straddle` changes its strike:** at every minute each path has the call and the put at the listed strike nearest to its own **forward** then, the level its options are priced from, of two as near the lower. The real day's candles beside it take their strike in the same way ([below](#the-real-day-at-the-money)). A path that has left the listed strikes by more than half a step has no price from there on. `straddle:2000000` keeps its strike.
- `tables` and `pivots` stand with `spot` alone. The straddle in `tables` is one pair, held to the close: that at the picture's own minute, whose strike is `held_strike_paise` beside them. `passed` says that the index has already gone through a level today; `reached_by` counts paths, once the paths have passed their test.
- `first` is the first picture of the session, `ago` the edges of each past minute as drawn 60 minutes before it, empty in the first hour.
- `expected` holds one measure on both sides, the average distance from the picture's minute to the close, up and down alike: what the options price, which for a bell is √(2 ÷ π) of their at-the-money volatility over the rest of the day by the clock, and what the paths make. `further_apart_than_95_of_100_days` holds the options' move against the one the size formula expects of the rest of the day, and that ratio against the same one on the past days with the same time left. It is `null` with `under_30_minutes_left` in the last half hour, for which no size was made.
- **A path on which trading halted** counts from there on beyond all others on its side. An edge that would fall on one is `null` and the chart's `missing` says `halted`. `halted.from_ts` is the first halt of all.
- `turns` is `null` with a reason: `too_late` from 15:15 on, `no_volatility` without India VIX.
- `turns.moves_beside_a_usual_day` says how far the paths and the past days move until then, both beside a usual day by their own India VIX: where the paths are drawn livelier they turn more often, and that is no contradiction.
- A contract's mean is `null` from the first halt on, `halted`, and where one path has no price, `a_path_without_a_price`; `without_a_price` counts them.
- `turns.premiums`, once its test has passed, is a list by contract: `{"contract":"pe:2000000","turns":"down_and_up","now_paise":…,"at_the_turn":{"middle_paise":…,"from_paise":…,"to_paise":…},"at_the_end":{…}}`, the last two with the middle one and where 90 of 100 lie. `turn_ts`, from 100 such paths on, is `{"middle_ts":…,"from_ts":…,"to_ts":…}`.

**The closest paths** come in the same answer, once a picture is kept (`ranked` is `null` until then); the charts hold their values as `ranked`, a list for each path in the order of `closest`, each a minute apart from the picture's own `minute_ts` to the close. No list holds a minute before it. Two of them are shown:

```json
{
  "ranked": {
    "form": "average_gap",
    "since_ts": 1678872600000,
    "scored_ts": 1678873560000,
    "passed": null,
    "within_paise": 1420,
    "close_paths": 37,
    "closest": [
      {"rank": 1, "path": 1204, "average_gap_paise": 410, "largest_gap_paise": 1150, "now_paise": 235},
      {"rank": 2, "path": 77, "average_gap_paise": 465, "largest_gap_paise": 980, "now_paise": -310}
    ],
    "missing": {}
  },
  "charts": [
    {
      "of": "spot",
      "ranked": [
        [2000845, 2000795, 2000835, 2000815, 2000765, 2000780, 2000865, 2000910, 2000855, 2000780, 2000775, 2000825, 2000825, 2000745, 2000675],
        [2000845, 2000770, 2000770, 2000800, 2000825, 2000850, 2000875, 2000885, 2000890, 2000885, 2000875, 2000855, 2000835, 2000820, 2000805]
      ]
    }
  ]
}
```

- They are paths of the **kept** picture, the one drawn at `since_ts`, and no paths of the fresh cloud.
- **Their gaps are those of the kept paths as they were drawn; their lines go on from the present.** The rest of each is made anew at `minute_ts` as every path of the picture is, but with the past days that the kept path is made of, run by run. So in every chart each list begins at the picture's own start, with the volatility, the gap and the time left of that minute. A past day that cannot lend from there on leaves `null` to the close.
- Paths that began with the same past day run nearly alike, so of these only the closest is listed.
- A path's gap at a minute is how far it stands from the index, in points, at every whole minute since `since_ts` that has a price; all minutes count the same. `average_gap_paise` is the mean, `largest_gap_paise` the greatest, `now_paise` the path less the index at the last priced minute, signed.
- A path is close where its average gap is at most `within_paise`, a quarter of the average half-width of the band over the same minutes. `close_paths` counts the close ones of all paths; `closest` lists at most ten of them, by average gap. None close: an empty list and no error. A path with an unknown value at a counted minute is never close.
- `passed` stays `null` until the test is judged, then `true` or `false`; the page says "closest so far" unless it is `true`, and even then speaks of the moves from here on, not of the lines' levels.
- Before 15 minutes have come, or without the index:

```json
{
  "ranked": {
    "form": "average_gap",
    "since_ts": 1678872600000,
    "scored_ts": 1678873140000,
    "passed": null,
    "within_paise": null,
    "close_paths": null,
    "closest": [],
    "missing": {"closest": "too_early"}
  }
}
```

## Keep this picture

`PUT /api/v1/replays/{id}/what-if/kept`, with the version of the picture on the screen:

```json
{"version": 3}
```

`200`, the picture that the paths are ranked against from now on:

```json
{"version": 3, "since_ts": 1678872720000}
```

Until somebody asks, the first picture since the start is the kept one, and a new seed or line starts anew. A new choice starts the ranking anew, and `ranked.since_ts` in the picture says from which minute. `409 what_if_moved` when that version is gone, `404` without a what-if. Going back before the kept minute gives the choice up: the next picture drawn is kept.

## The chain on a line

`GET /api/v1/replays/{id}/what-if/chain?line=normal&ts=…&spread=1`

```json
{
  "version": 1,
  "line": "normal",
  "ts": 1678873800000,
  "spot_paise": 2001125,
  "at_the_money_paise": 2000000,
  "strikes": [
    {
      "strike_paise": 1995000,
      "ce": {"price_paise": 10030, "spread_paise": 15, "spread_days": 12, "at_the_start_paise": 9755, "iv": 0.128, "beyond_traded_strikes": false, "missing": {}},
      "pe": {"price_paise": 3905, "spread_paise": 10, "spread_days": 9, "at_the_start_paise": 4300, "iv": 0.128, "beyond_traded_strikes": false, "missing": {}}
    },
    {
      "strike_paise": 2000000,
      "ce": {"price_paise": 7100, "spread_paise": 10, "spread_days": 14, "at_the_start_paise": 6915, "iv": 0.128, "beyond_traded_strikes": false, "missing": {}},
      "pe": {"price_paise": 5975, "spread_paise": 10, "spread_days": 14, "at_the_start_paise": 6460, "iv": 0.128, "beyond_traded_strikes": false, "missing": {}}
    },
    {
      "strike_paise": 2005000,
      "ce": {"price_paise": 4775, "spread_paise": 10, "spread_days": 9, "at_the_start_paise": 4665, "iv": 0.128, "beyond_traded_strikes": false, "missing": {}},
      "pe": {"price_paise": 8650, "spread_paise": 15, "spread_days": 12, "at_the_start_paise": 9210, "iv": 0.128, "beyond_traded_strikes": false, "missing": {}}
    }
  ]
}
```

- `price_paise` is the middle of what a buyer pays and a seller gets, whatever `spread` says. `spread` is `0`, `1`, `3` or `10`, anything else is `400`; left out it is `0`.
- `spread_paise` is **the whole spread,** so a buyer pays half of it more and a seller gets half of it less: the one measured on past days for an option at that distance, on that side of the money, with that time left and at that speed of the index, times `spread`, in steps of 5 paise and never below them. `spread_days` is on how many past days that figure rests.
- With `spread=0` both are `null` and nothing is missing. Otherwise a `null` has its reason under `missing.spread_paise`: `no_day_measured` where no past day had a quote for such an option, or no table is installed; `no_price` where the option has none; `a_traded_price` on the real day, whose prices are trades and no middles.
- The offer's `spreads.days` are read from the same table; without one `spreads` is `null` with `no_day_measured`.
- **On the real day** `ts` may be any minute that has passed since 09:20, also one before the picture (E34:104): the prices are the trades of that minute, and `at_the_start_paise` stays the price at the picture's own minute, which is then the later one. On a drawn line, and for a `reading`, `ts` is a minute of the picture, anything else is `400`.
- A strike that never traded before the start is not in the list.

## The real day at the money

`GET /api/v1/replays/{id}/what-if/real?of=atm_straddle`, or `atm_iv`; anything else is `400` on `of`.

The answer has the form of the replay's own `series` for the same name, `from_ts`, `after`, `value` and `strike`, and on a day by the minute `open`, `high` and `low` as well. One thing is otherwise: **the strike of each minute is the listed one nearest to the options' own forward of that minute** (E34:102, the operator, 31 December 2026), as on the paths, and not the one nearest to the index. A candle has one strike from its open to its close.

- The forward is read as the picture reads it: from the calls and puts that traded in that minute, the middle of the five pairs nearest the money. So the last candle before the picture and the first minute of its paths have the same strike.
- On a day by the second each second has its own forward, from the prices of the minute that ends with it.
- While the settlement's average is taken, the index stands in its place, as in the picture.
- A minute without one traded pair has no strike and no price: `null`.
- `chain` keeps `at_the_money_paise` as the strike nearest to the index: there it marks a row, and no price hangs on it.

## What if a share moves

`GET /api/v1/replays/{id}/what-if/share?of=HDFCBANK&percent=-1`; without `of` and `percent` the answer has the movers alone and `asked` is `null`.

```json
{
  "version": 1,
  "minute_ts": 1678867200000,
  "ends_ts": 1678870800000,
  "movers": [
    {"of": "HDFCBANK", "weight_percent": 13.1, "usual_hour_percent": 0.42, "furthest_percent": 1.68, "prices_until": "2023-03-14", "days_without_prices": 0, "refused": null},
    {"of": "RELIANCE", "weight_percent": 8.4, "usual_hour_percent": null, "furthest_percent": null, "prices_until": "2023-02-20", "days_without_prices": 15, "refused": "no_prices"},
    {"of": "banks", "weight_percent": 31.0, "usual_hour_percent": 0.35, "furthest_percent": 1.05, "prices_until": "2023-03-14", "days_without_prices": 0, "refused": null}
  ],
  "asked": {
    "of": "HDFCBANK",
    "percent": -1.0,
    "usual_hours": -2.4,
    "alone_percent": -0.13,
    "paths": 1874,
    "of_paths": 2000,
    "missing": null,
    "levels": {
      "minutes": [1678867200000, 1678867260000],
      "p5": [2000455, 1999010], "p25": [2000455, 1999420], "p50": [2000455, 1999705], "p75": [2000455, 1999985], "p95": [2000455, 2000390]
    },
    "without": {"p5": 1995210, "p25": 1998330, "p50": 2000470, "p75": 2002610, "p95": 2005740}
  }
}
```

- `movers` are the five heaviest shares of the day's list and the banks as one, in this order; a list that names fewer gives fewer. `usual_hour_percent` is the size of a usual hour of the share for the next 60 minutes, `furthest_percent` the largest move that was tested, up or down. `prices_until` is the last day before this one of which its minutes are held, `days_without_prices` the trading days since; the size of a usual hour is made from the days that are held, so the page says so where some are missing.
- `refused`, of a mover and as `asked.missing`: `not_tested` (this minute, or this form of the paths, has not passed the test), `too_late` (after 14:15), `no_weight` (no list younger than 240 days names it), `no_prices` (too few of the days before, or of the paths' past days, hold its prices), `too_few_hours`, `no_vix`, `beyond_tested` (further than `furthest_percent`). With `missing` the figures of `asked` but `of`, `percent` and `of_paths` are `null`.
- `levels` are the index in paise at each of the next 60 minutes on the paths that could answer, `without` the same paths after the hour as they are drawn. `alone_percent` is the weight times the move and needs no path.
- `percent` is any number but 0, with at most two decimals, up to 20 either way; anything else is `400`, and so is an `of` that is not in `movers`.
- Where the shares are not installed, or for a stock, the whole answer is `422 what_if_refused` with `no_shares`, and the page shows no such question. The offer says so before: `shares` is `true` or `false`.
- It draws nothing and changes no picture. It answers for the picture that stands, named by `version`, on a replay and on the running day.

## What an option is worth by time and level

`GET /api/v1/replays/{id}/what-if/table?contract=straddle:2000000&step=5000`

```json
{
  "version": 1,
  "minute_ts": 1678867200000,
  "contract": "straddle:2000000",
  "strike_paise": 2000000,
  "days_left": 1,
  "lot_units": 50,
  "now": {"ts": 1678867200000, "index_paise": 2000455, "price_paise": 16240, "price_is": "traded", "last_trade_paise": 16240, "iv": 0.131402},
  "wanted_paise": 18890,
  "highest": {"paise": 18890, "ts": 1678853820000},
  "higher_before_half_past_nine": {"paise": 19420, "ts": 1678852080000},
  "levels_paise": [1980000, 1985000, 1990000, 1995000, 2000000, 2005000, 2010000, 2015000, 2020000],
  "nearest": 4,
  "rows": [
    {
      "is_settlement": false,
      "ts": 1678869000000,
      "minutes": 30,
      "times": null,
      "iv": 0.132015,
      "paise": [23890, 20775, 18240, 16540, 15835, 16180, 17530, 19775, 22710],
      "index_paise": [7980, 4850, 2290, 560, -160, 195, 1560, 3820, 6775],
      "time_paise": [-265, -285, -300, -310, -310, -305, -295, -280, -265],
      "volatility_paise": [-65, -30, 10, 50, 65, 50, 25, -5, -40],
      "missing": [null, null, null, null, null, null, null, null, null],
      "needs": [
        {"way": "below", "paise": null, "missing": "level_not_judged_yet"},
        {"way": "above", "paise": null, "missing": "level_not_judged_yet"}
      ]
    }
  ],
  "missing": null
}
```

- **By the price rule alone:** no path, no chance. A cell is what the option, or the straddle, is worth by the rule if the index stands at that level at that time. It draws nothing and changes no picture, and it answers for the picture that stands, named by `version`, on a replay and on the running day.
- `contract` is `ce:`, `pe:` or `straddle:` with a strike of the day's chain in paise, or `atm_straddle`. A reading takes `straddle:` as well.
- `step` is `5000`, `10000` (left out) or `20000` paise: nine levels that far apart around the one nearest to `now.index_paise`, whose place is `nearest`.
- **The rows** are now and 15, 30, 60, 90 and 120 minutes later, as far as they lie before 15:00 on an expiry day and before the close on others, and at the end the settlement. Its columns are the average of the index over the last 30 minutes, and its cells what the option pays; `minutes` and `iv` are `null` there. `iv` is the option's own yearly volatility in that row while the index stands.
- **What makes a cell:** `now.price_paise` and the three parts of a cell add up to it, to the paisa: the index's way, time and the option's own volatility, the smile's part within the last.
- `now.price_is` is `traded` (every leg in this very minute), `typed`, or `by_the_rule`. The table begins at that price (E34:106). A trade out of the money says how lively the market prices: the smile moves in proportion until the option costs it, as for a typed price. A trade in the money says next to nothing of that, for its price hangs on the forward: the forward moves until the option costs it, and the smile stays as it was read. A straddle has a trade of each kind, so each of its legs costs what it traded at. A trade that fits neither way is passed over: `price_is` is then `by_the_rule` and `last_trade_paise` holds the trade, so that the page can say so. `last_trade_paise` is `null` where nothing traded in the minute, and where the index or the time is typed.
- **With `live=true`** on the running day it stands at the last second that came in, between two pictures too: `now.ts`, `now.index_paise` and the last prices of its options, each heard within the last minute, on the smile of the last picture. `version` and `minute_ts` stay the picture's, and `highest` counts the last price too. No smile is read anew for it. Where a price is not there the rule carries the picture's price to where the index stands. The page asks once a second while the day runs, every ten seconds once the prices have stopped for a minute. Without fresher prices than the picture's, and on any other day, `live` changes nothing.
- `highest` is the highest price after half past nine and the end of its minute; `higher_before_half_past_nine` is there only where the first quarter saw a higher one. `wanted_paise` is what was asked for with `wanted`, else `highest`.
- **Typed figures** take the place of the market's, each by itself: `index` and `price` in paise, `at` a minute of this day, `wanted` in paise. A price moves the whole smile in proportion until the option costs it. A level or a time without a price is reached by the rule, so not further than 3% or 135 minutes.
- **Volatility** goes as the rule tells, or with `volatility` and `within` (15, 30, 60 or 120 minutes) from today's to that yearly level along the market's clock, and then stays. With `side=volatility` the rows are 0.8 to 2 times the rule's volatility (`times`) at one minute, `later` 0, 30, 60 or 120 minutes from now.
- **The level that a price needs** (`needs`): on the side that lifts the option, both sides for a straddle. It is told only where its question has passed: `level_not_judged_yet` and `level_not_good_enough` say why it is not. The marks stand in `levels.json` beside the rule's file and count only for that file. Other reasons: `out_of_reach` (further than 3%), `at_every_level` (a straddle worth more than that wherever the index stands), `too_late`.
- `missing` of the whole answer, with `rows` then `null`: `out_of_reach`, `not_measured_so_far_ahead`, `less_than_it_pays_at_once` and `no_volatility_fits` for a typed price, `part_of_the_settlement_is_known` for another time in the last half hour of an expiry day, `too_late` for a `later` after its end.
- A figure outside these bounds is `400`.

## Why a price moved, what time takes, the Greeks, the peak

`GET /api/v1/replays/{id}/what-if/reading?line=normal&ts=…&contract=pe:2000000`

```json
{
  "version": 1,
  "line": "normal",
  "ts": 1678873800000,
  "contract": "pe:2000000",
  "strike_paise": 2000000,
  "lot_units": 50,
  "why": {
    "from_paise": 6460,
    "by_the_minute": {
      "index_paise": [0, -125, -210, -265, -305, -330, -335, -325, -310, -285, -255, -235, -210, -195, -195, -200, -210, -235, -260, -290, -320],
      "time_paise": [0, -10, -15, -25, -35, -40, -50, -60, -65, -75, -85, -90, -100, -110, -115, -125, -135, -140, -150, -160, -165],
      "volatility_paise": [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
      "smile_paise": [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
      "futures_gap_paise": [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    },
    "to_paise": 5975,
    "index_paise": -320,
    "index_beyond_delta_paise": 5,
    "time_paise": -165,
    "volatility_paise": 0,
    "smile_paise": 0,
    "futures_gap_paise": 0,
    "left_over_paise": 0
  },
  "time": {
    "ts": 1678872600000,
    "price_paise": 6460,
    "worth_now_paise": 0,
    "time_value_paise": 6460,
    "takes": [
      {"by": "minutes", "by_ts": 1678873500000, "paise": 125},
      {"by": "close", "by_ts": 1678874400000, "paise": 250},
      {"by": "next_morning", "by_ts": 1678938600000, "paise": 2390},
      {"by": "expiry", "by_ts": 1678960800000, "paise": 6460}
    ],
    "makes_good": [{"by": "minutes", "by_ts": 1678873500000, "up_paise": null, "down_paise": -255}],
    "if_nothing_moves": [6460, 6455, 6445, 6435, 6430, 6420, 6410, 6405, 6395, 6385, 6380, 6370, 6360, 6355, 6345, 6335, 6330, 6320, 6310, 6305, 6295, 6285, 6280, 6270, 6260, 6250, 6245, 6235, 6225, 6220, 6210],
    "part_so_far": {"lower": 165, "normal": 165, "upper": 165, "added": 165, "real": null},
    "trusted": null,
    "missing": {"trusted": "not_judged_yet", "makes_good.up": "no_such_move", "part_so_far.real": "not_reached_yet"}
  },
  "greeks": {
    "picture": {
      "spot_paise": 2000455,
      "price_paise": 6460,
      "iv": 0.128,
      "delta": -0.4875,
      "gamma": 0.002379,
      "theta_next_hour_paise": -125,
      "vega_a_point_paise": 520,
      "one_strike_up_paise": -2145,
      "one_strike_down_paise": 2735,
      "one_strike_up_with_the_smile_paise": null,
      "one_strike_down_with_the_smile_paise": null,
      "missing": {"with_the_smile": "prices_not_passed"}
    },
    "lines": {
      "lower": {
        "spot_paise": 1993175,
        "price_paise": 10480,
        "iv": 0.128,
        "delta": -0.6607,
        "gamma": 0.002248,
        "theta_next_hour_paise": -80,
        "vega_a_point_paise": 465,
        "one_strike_up_paise": -3015,
        "one_strike_down_paise": 3570,
        "one_strike_up_with_the_smile_paise": null,
        "one_strike_down_with_the_smile_paise": null,
        "missing": {"with_the_smile": "prices_not_passed"}
      },
      "normal": {
        "spot_paise": 2001125,
        "price_paise": 5975,
        "iv": 0.128,
        "delta": -0.4709,
        "gamma": 0.002434,
        "theta_next_hour_paise": -85,
        "vega_a_point_paise": 510,
        "one_strike_up_paise": -2055,
        "one_strike_down_paise": 2660,
        "one_strike_up_with_the_smile_paise": null,
        "one_strike_down_with_the_smile_paise": null,
        "missing": {"with_the_smile": "prices_not_passed"}
      },
      "upper": {
        "spot_paise": 2007760,
        "price_paise": 3370,
        "iv": 0.128,
        "delta": -0.3163,
        "gamma": 0.002169,
        "theta_next_hour_paise": -75,
        "vega_a_point_paise": 455,
        "one_strike_up_paise": -1325,
        "one_strike_down_paise": 1865,
        "one_strike_up_with_the_smile_paise": null,
        "one_strike_down_with_the_smile_paise": null,
        "missing": {"with_the_smile": "prices_not_passed"}
      },
      "added": {
        "spot_paise": 2005000,
        "price_paise": 4330,
        "iv": 0.128,
        "delta": -0.3784,
        "gamma": 0.002321,
        "theta_next_hour_paise": -80,
        "vega_a_point_paise": 485,
        "one_strike_up_paise": -1615,
        "one_strike_down_paise": 2190,
        "one_strike_up_with_the_smile_paise": null,
        "one_strike_down_with_the_smile_paise": null,
        "missing": {"with_the_smile": "prices_not_passed"}
      },
      "real": null
    },
    "missing": {"lines.real": "not_reached_yet"}
  },
  "peak": null,
  "smile": {
    "start": [
      {"strike_paise": 1980000, "iv": 0.141},
      {"strike_paise": 1990000, "iv": 0.133},
      {"strike_paise": 2000000, "iv": 0.128},
      {"strike_paise": 2010000, "iv": 0.126},
      {"strike_paise": 2020000, "iv": 0.127}
    ],
    "there": [
      {"strike_paise": 1980000, "iv": 0.143},
      {"strike_paise": 1990000, "iv": 0.134},
      {"strike_paise": 2000000, "iv": 0.128},
      {"strike_paise": 2010000, "iv": 0.126},
      {"strike_paise": 2020000, "iv": 0.128}
    ]
  },
  "priced_in": {"priced_percent": 0.52, "moved_percent": 0.61, "times": 1.17},
  "range": {"by_the_rule_s_range_paise": [5795, 6155]},
  "missing": {"peak": "no_fast_move"}
}
```

- `why`: the parts add up to `to_paise − from_paise`, and `by_the_minute` holds the same five from the picture's minute to `ts`, so they add up at every minute. On a line `left_over_paise` is 0, on `line=real` it is what the rule does not explain. `index_beyond_delta_paise` is gamma's part of `index_paise`, what the index did beyond delta times its move, and is never added to the sum. What rounding to 5 paise leaves stands with the volatility. On `line=real` after 15:00 of an expiry day volatility cannot be read: `time_paise` holds time, volatility and smile together, the other two are `null` with `one_with_time`, and `left_over_paise` stays what it was. A minute in which the contract did not trade has its parts and no `left_over_paise`; one whose smile cannot be read is `null`, and the next is a longer step. `time.part_so_far` is `time_paise` of the same minute with its sign turned round.
- `time.takes` holds the horizons the day has, each with its `by`: `minutes` (the next 15 and 60), `three` (15:00), `close`, `next_morning` (09:20, with a day left) and `expiry`; on an expiry day the close is the `expiry` and stands once. One past the expiry is left out. `makes_good` has the same horizons, up and down, `null` with `no_such_move` where no move of the index up to 5% can do it; for `atm_straddle` it is the move that makes both together worth today's sum. The rule is measured up to 135 minutes ahead, so a horizon further off is `null` with `not_measured_so_far_ahead` under `makes_good.<by>`. `if_nothing_moves` is the dashed line of the contract's chart, `part_so_far` what time has taken up to `ts`, for every line.
- `greeks.picture` stands at the picture's minute, `greeks.lines` on every line at `ts`, so one request serves a minute of the pointer. A line that isn't there is `null` with `no_added_line`, the real day after the replay's second with `not_reached_yet`. `theta_next_hour_paise` is over the next 60 minutes of trading.
- `priced_in` stands for the whole line, from the picture's minute to its end, and on `line=real` for the minutes gone by: what was priced for them beside what moved in them. It hangs neither on the contract nor, on a drawn line, on `ts`.
- `range.by_the_rule_s_range_paise` is the price at both ends of the range of the rule's numbers. One number at a time goes to either end, the others stay, the line's volatility is followed anew, and the lowest and the highest price stand here; `null` with `no_range` where a number has none.
- `contract=atm_straddle` answers the same fields for the two together, `smile` among them, since it is the chain's and not the contract's. It is **one pair, held**: the strike nearest to the options' forward at the picture's minute, the same as `strikes.at_the_money_paise` of the setting, which stands in `strike_paise`, and it stays that strike at every `ts`.
- In the last half hour of an expiry day `smile` is `null`, with `part_of_the_settlement_is_known`.

After a fast move `peak` is not `null`. It stands at the picture's minute, whatever `ts` a reading asks for; here the premium went from ₹93.20 to the ₹64.60 of `greeks.picture`:

```json
{
  "since_ts": 1678868940000,
  "way": "fall",
  "highest": {"paise": 9320, "ts": 1678871160000, "spot_paise": 1995830},
  "days_highest": {"paise": 9320, "ts": 1678871160000},
  "level_to_see_it_again_paise": 1995340,
  "moves_still_paise": -5115,
  "measured_as_far_percent": 3.0,
  "went": {"index_paise": -2505, "time_paise": -200, "cooled_paise": -155},
  "worth_at_the_peak_s_level": [
    {"by_ts": 1678873500000, "paise": 8840, "taken_paise": 480, "by_time_paise": 330, "by_calmer_prices_paise": 150},
    {"by_ts": 1678874400000, "paise": 8655, "taken_paise": 665, "by_time_paise": 510, "by_calmer_prices_paise": 155}
  ],
  "missing": {}
}
```

- Until its test has passed for this side, `level_to_see_it_again_paise`, `moves_still_paise`, `went` and `worth_at_the_peak_s_level` are `null`, with `peak_not_judged_yet`, or `peak_failed` once it has been judged and failed; a level further away than the rule was measured has `out_of_reach`. The reasons stand in `missing` under `level_to_see_it_again`, `moves_still`, `went` and `worth_at_the_peak_s_level`.
- `level_to_see_it_again_paise` holds at this minute: time stands still, and the rule answers with its dial for as many minutes as have gone by since the peak, at most 120, the stretch over which it was measured after a fast move.
- `worth_at_the_peak_s_level` is what the contract would be worth with the index back where it stood at the peak, `highest.spot_paise`: in 60 and in 120 minutes, if the day lasts that long, and at the close, on an expiry day at the settlement. `taken_paise` is the peak's price less that, and it has two parts that add up to it: `by_time_paise` is what would be gone if nothing but time had passed since the peak, with the peak's own volatility, and `by_calmer_prices_paise` is the rest, below 0 where volatility would stand higher than at the peak. A time further off than the 135 minutes the rule is measured for keeps its row, `null` with `not_measured_so_far_ahead` under `worth_at_the_peak_s_level.paise`; a peak whose own smile cannot be read gives the loss whole, with `no_smile` under `worth_at_the_peak_s_level.by_time_paise`. The whole list is `null` with `out_of_reach` where the level is more than 3% away, `no_index` where the index had no price at the peak, and `too_late` at the day's last minute.
- `went` leads from the peak to the price now, shown to 5 paise: its three parts add up to that, to the paisa. Past 15:00 of an expiry day it is `null` with `part_of_the_settlement_is_known`.
- For `atm_straddle`, `way` is that of the last fast move, and the level is looked for on that side alone; a move to the other side could bring the straddle back as well. No test has judged a straddle, so these four fields stay `null` with `peak_not_judged_yet`.
- A contract without a trade since the move began has no `peak`: `not_traded_since_the_move_began`.

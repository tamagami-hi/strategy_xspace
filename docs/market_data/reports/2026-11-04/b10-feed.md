# B10's feed on beonedge, 2026-11-04

**Written by the `data` track on 2026-11-04 at 23:15 IST, from runs between 19:46 and 19:49 IST on a trading day, after the close, with tickvault idle.** Every documented example request of [the manual](../../../manual/feed-api.md), rewritten to real dates, answered through `ssp-feed check` from the archive and from the store. Never rewritten; a later check gets a report of its own.

## When, and how

The idle checks, the machine, the lock and the cleanup are [B2's report](b2-store.md)'s, whose run this followed under the same lock: twelve checks here, one before each `ssp-feed check`, from 19:46:53 to 19:49:03, each with 0 raw files written in the last 5 minutes and every folder's last archived day 2026-11-04.

`ssp-feed:b10-c1e538d` (100 MB, `docker/feed.Dockerfile`) ran as `ssp-check-b10` at the feed's own caps, with the store mounted read-only:

```bash
ssh -o BatchMode=yes beonedge "docker run --rm --pull never --user 10001:10001 --network none --read-only --tmpfs /tmp --cap-drop ALL --security-opt no-new-privileges:true -i --name ssp-check-b10 --cpus 0.5 --memory 256m -v /srv/data/DATA_DOWNLOADER/ARCHIVE:/data/archive:ro -v /srv/backup/market_data_cache:/data/store:ro --entrypoint /bin/sh ssp-feed:b10-c1e538d -c '<requests to /tmp/requests.txt, then> ssp-feed check --archive /data/archive --registry /data/store/check-b2/registry --admin /data/store/check-b2/admin-rows.json --requests /tmp/requests.txt [--cache /data/store/check-b2/cache-1024-zstd1-security]'" < requests.txt
```

The registry and the admin rows are B2's, and the store its `cache-1024-zstd1-security`, holding 2026-11-03 and 2026-11-04 at the chosen encoding. The raw reports and the requests are in [b2-b10-evidence/](b2-b10-evidence/). Peak memory is `VmHWM`, read from `/proc/<pid>/status` every 0.2 s while the process ran.

## The documented requests

Dates are 2026-11-04. 12,864 is the id of `OPT:NFO:NIFTY:2026-11-09:2370000:CE`, the middle strike of that expiry; 408 is `IDX:NSE:NIFTY`. Times are the route's own, at half a core; a request's source is what its `meta.source` says, and CSV and the stream carry none.

| Request | Status | Archive: source | ms | bytes | Store: source | ms | bytes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `days` | 200 | archive | 2.9 | 2,123 | archive | 46.6 | 2,153 |
| `instruments` | 200 | archive | 0.4 | 456 | archive | 0.5 | 456 |
| `candles`, 5m, derived | 200 | derived | 1348.1 | 5,942 | derived | 218.1 | 5,942 |
| `seconds`, CSV | 200 | - | 874.1 | 90,115 | - | 84.4 | 90,115 |
| `seconds`, JSON | 200 | archive | 1090.8 | 109,192 | store | 89.5 | 109,190 |
| `chain`, atm±10, `greeks=1` | 200 | archive | 1130.2 | 11,695 | store | 385.7 | 11,693 |
| `stream`, atm±5 | 200 | - | 1372.9 | 5,491,927 | - | 934.7 | 5,491,927 |
| `underlyings` | 200 | archive | 12.9 | 147,225 | archive | 18.9 | 147,225 |
| `seconds`, a day not archived | 404 | no_data | 0.7 | 131 | no_data | 0.7 | 131 |
| `snapshot` | 200 | archive | 1306.7 | 309 | store | 182.4 | 307 |

Each answered with the status the manual gives, and the day not archived with `404 no_data`. `ssp-feed check` keeps sizes and codes, not bodies, so these rows are no comparison of values; the routes' tests are. The store's bytes equal the archive's but for `meta.source` saying `store`, two bytes shorter, and `days`, which marks the two stored days `in_store` and gives their `seconds`. The CSV is the same 90,115 bytes either way, and the stream the same 5,491,927.

**What can be backtested.** `underlyings` answered 147,225 bytes. `check register`'s catalogue over the same archive, registry and admin rows, compact, with the envelope added, is 147,237: 12 more, exactly the digits of its `as_of_ts`, which `ssp-feed check` gives as 0. That is a length, not a comparison of the values; `tests/integration/feed/tables.rs` compares the two objects field by field over the fixtures.

## Large requests at the feed's caps

The review's case: 50 options by 3 fields over the whole of 2026-11-04, 50 stocks' depth, and a snapshot of 200 stocks.

| Request | Archive s | MB | `VmHWM` MiB | Store s | MB | `VmHWM` MiB |
| --- | --- | --- | --- | --- | --- | --- |
| 50 options by 3 fields, Arrow | 1.4 | 22.5 | 134.6 | 5.0 | 22.5 | 108.9 |
| the same, CSV | 1.5 | 9.9 | 49.1 | - | - | - |
| the same, JSON | 1.5 | 12.0 | 99.0 | 2.5 | 12.0 | 93.7 |
| 200 stocks by 3 fields, `snapshot` | 19.6 | 0.0 | 31.3 | 17.1 | 0.0 | 27.7 |
| 50 stocks' depth, Arrow | 11.5 | 31.9 | 93.9 | 11.5 | 31.9 | 166.6 |
| 50 stocks' depth, JSON | 13.2 | 34.2 | 261.4 | - | - | - |

Nothing was killed. `ssp-feed check` parses every JSON body whole, which a server does not, so its JSON rows overstate, and that parse is the depth page's 261.4 MiB. On the synthetic day of `20eb32f`'s message the real server held 160.2 MiB for that page. The 50 stocks and the 200 name some stock not listed that day, so their group reads the archive (`00a1a8b`), store or no store. Where the store did answer, 50 options took longer than the archive, 5.0 s against 1.4 in Arrow: each security decodes its blocks again, and plan §7's decoded-block cache is not built.

## What stays open

- Eight maximal pages in flight at once would pass 256 MiB. One request fits; the plan's limits together do not.
- `greeks=1` was not exercised with a rate: the admin rows hold no risk-free rate, so the plan says its Greeks are absent.

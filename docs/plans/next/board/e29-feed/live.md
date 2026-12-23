# E29, part 4: the documents, the checks, going live

T12 to T15 of [the plan](README.md).

## T12: the documents (cloud)

- **[feed-api.md](../../../../manual/feed-api.md), the manual,** is the contract a consumer reads, and Claude through E28's `read_manual`. Rewrite what changed:
  - the opening, "Running it", the routes, the limits, the paging and the caching, as T1 to T11 build them; every "until tickvault writes candles (BAR-4)" goes;
  - **"Two sources"**, a new short section from [data.md](data.md#the-two-sources-differ): which days each has, that they differ and are never mixed, that an option has candles only while its expiry is the nearest, that an untraded option's price stands still in the archive, `-BE` and other series, what a built day candle's close is, that nobody knows whether FYERS adjusts for splits and bonuses;
  - **"Reading a long range"**, with the client below;
  - `snapshot`'s 200 keys: with option keys the URL passes 8 KB and nginx refuses it with 414, so ask at most about 150 options;
  - **who the data is for**, in one line: the operator's own programs, never passed on.
- [feed-api-plan](../../../../market_data/next/feed-api-plan.md): its status line, §1, §4, §6 and §7 to what is built. Once T14 is done it holds nothing planned, and the local session moves it to `completed/`.
- [http-api](../../http-api.md) §8's sentence that `ssp-feed`'s catalogue answers `seconds` alone; [candles-plan](../../../../market_data/next/candles-plan.md)'s two mentions of the feed's candles as not built; [architecture](../../architecture.md) §2's `feed` row, §4's mounts and the `SSP_CANDLES_DIR` row; `config/env.example` and the stack's `.env.example` comments.
- [containers-and-deployment](../../../../manual/containers-and-deployment.md): `--candles` in the check's command, and step 2's feed application as T14 lists it.

**The client,** in the manual and run by T13 and T14. It needs `requests` and `pyarrow`:

```python
import os
import pyarrow as pa
import requests

FEED = os.environ["SSP_FEED_URL"]
HEADERS = {
    "CF-Access-Client-Id": os.environ["SSP_FEED_CLIENT_ID"],
    "CF-Access-Client-Secret": os.environ["SSP_FEED_CLIENT_SECRET"],
}


def candles(keys: list[str], timeframe: str, start: str, end: str) -> pa.Table:
    asked = {"key": keys, "timeframe": timeframe, "from": start, "to": end, "format": "arrow"}
    pages, cursor = [], None
    while True:
        page = asked if cursor is None else {**asked, "cursor": cursor}
        answer = requests.get(f"{FEED}/candles", params=page, headers=HEADERS, timeout=150)
        answer.raise_for_status()
        pages.append(pa.ipc.open_stream(answer.content).read_all())
        cursor = answer.headers.get("x-next-cursor")
        if cursor is None:
            return pa.concat_tables(pages)


nifty = candles(["IDX:NSE:NIFTY"], "5m", "2024-01-01", "2025-01-01")
```

**Tests first:** the Docs page's own tests (`ui/tests/pages/docs/`) read every manual and its links.

## Who the data is for

The brokers and the exchanges whose prices these are do not let them be passed on. **So the API serves the operator's own programs alone** (decision 4): one named token each, and none for an application that clients or other people look at. Let Claude run the script on the operator's computer and read its results, not the raw files.

## T13: the checks here (local)

1. **The full local CI** on the branch's tip, then the landing (the [board's](../README.md#how-each-round-works-agreed-with-the-operator-2026-12-11) round).
2. **`ssp-feed check` on the server's real files,** after the market's close, in a one-off container at the API's own limits (half a core, 256 MiB), named `ssp-check-e29`, with the archive, the store and the candle root mounted read-only and no network, as [B10's report](../../../../market_data/reports/2026-11-04/b10-feed.md) ran it. The test stack has no feed container.
3. **Right:** for one day each of 2019, 2022, 2024 and December 2026, the candles of NIFTY, SENSEX, India VIX, five stocks (`M&M` among them), two futures and four options (one a stock's) against the same files read by `tools/fyers`' own Python decoder. Every value equal, every absent one absent.
4. **How long and how much,** in place of this plan's estimates. For each: seconds to the first byte, rows, bytes plain and compressed, pages, peak memory (`VmHWM`):

   | Request | Watch for |
   | --- | --- |
   | NIFTY, `1m`, 2018 to 2026 | pages, and none over 90 s |
   | one stock, `1m`, one year | the slow case: a whole `EQUITY` file a day |
   | 100 stocks, `1m`, one month | memory |
   | one stock, `1d`, 1997 to 2026 | T5, the year files |
   | an option over its life; a stock's chain at one minute | |
   | `instruments` by `expiry`; `days` of a stock over a year; `underlyings`; `indices` | first, cold, and again |
   | two of the heaviest at once | under 256 MiB |

   A page over 90 s, or memory over 200 MiB, goes back to the cloud with its numbers.
5. **`python3 -m tools.fyers days`**, so the year files reach the last top-up, only on the operator's word: it writes to the candle folder.

## T14: live, with the operator

Needs the operator's go, as every deploy (rule 2, DEP-8), and answers to decisions 2 and 4. The Cloudflare and `.env` steps are the operator's own hands (rule 3).

1. **The release with E29 on live,** `SSP_FEED_ACCESS_AUD` still empty: nothing is open. Its deploy checks the candle mount of both containers. `/health` on the server says `"candles":"ok"`, and `"status":"unconfigured"` still.
2. **Cloudflare, a token:** Zero Trust, Access controls, Service credentials, Create service token, named after the application (`feed-research-scripts`). The secret is shown once and goes straight into that application's own settings. A token lives one year unless another duration is chosen; an expired one stops working without a word from here.
3. **Cloudflare, the application:** self-hosted, `strategy-space-feed`, the existing address with the path `/api/feed`, one policy with the action **Service Auth** naming that token, not "any service token" ([containers-and-deployment](../../../../manual/containers-and-deployment.md), step 2).
4. Its *Application Audience (AUD) Tag* into the server's `.env` as `SSP_FEED_ACCESS_AUD`, then `release_manager/status.sh --do reload`. `/health` says `"status":"ok"`.
5. **Checked from outside:** `/api/feed/v1/days` with no token is refused by Cloudflare; with the token it answers; the token opens neither `/` nor `/api/mcp`; E28's token, if there is one, does not open `/api/feed`; a signed-in browser is refused.
6. **The first application:** the manual's client on the operator's computer, one year of NIFTY's 5-minute bars, compared with the dashboard's replay chart on three days. The log names the token on each request.

**To undo it:** delete the token in Cloudflare and that application stops; empty the setting and reload, and every one does.

**A rollback** needs nothing: the release before mounts no candles in the feed and stores nothing.

## T15: the close (local)

The report under `docs/market_data/reports/<date>/`: T13's tables, T14's outside checks, what was not confirmed and now is. Tally's records: milestone E29 and its tasks, the operator's answers as decisions (new `FEED-` rows, and FEED-1's status, since OHLC by default is then true), E15's task 1 closed by [data.md](data.md) with this plan's commit. The board's row 55, CLAUDE.md's one line, and the feed's plan moved to `completed/`.

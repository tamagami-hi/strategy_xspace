# Connect Claude

Claude can read your StrategySpace work for you: your strategies, your runs and what was shared with you, your sweeps, analyses and jobs, the market data the store holds, and these manuals. You ask it in plain words, such as "which of my runs this month had the best Sharpe, and why is its drawdown unknown?", and it answers from the same figures the results pages show.

It connects through StrategySpace's MCP server at `/api/mcp`. MCP is the protocol Claude uses to call another program's tools.

## What Claude can and cannot do

Claude reads as you, never as an admin. It sees what you see on the dashboard and nothing more: another user's run does not exist for it until that user shares it with you, even when your account is the admin's.

It **reads only**. It cannot start, cancel or delete a run, a sweep or an analysis, save or change a strategy, share anything, or lock or spend a hold-out. It can check a strategy document you are writing with `validate_strategy`, which saves nothing, and compare runs, which writes nothing.

What it reads, by tool:

- **The market:** whether the market is open, how many underlyings hold per-second and minute data and which, their days, minute and candle days, instruments, an option chain around the spot, and one instrument's bars for a day, from the per-second archive or, for the many past days it does not hold, from the one-minute candle files.
- **Strategies:** yours, newest first or by a part of the name, each version, a document checked against the rules, a strategy's hold-out dates, and the document's schema.
- **Runs:** yours, newest first, by status, strategy or a part of the name, and those shared with you, with their metrics, days, trades, breakdowns, slippage and adjustments, and up to six compared.
- **Research:** your sweeps with their trials and surfaces, analyses with their reports and tables, and your jobs.
- **The manuals:** this one and getting started, strategies, expressions, sweeps, the simulator, What if, the underlyings and the feed API.

**A list gives each run's headline:** net profit, trades, win rate, maximum drawdown and Sharpe of its base view, with its notes. Everything else, and why a figure is unknown, comes when Claude reads that run by itself. A question about another metric over many runs therefore takes one call a run; in a sweep, Claude can sort the trials by any metric a sweep may optimise.

**What a run left out is named, not counted in.** A label such as "2 positions left out: an exit had no price" stands beside every total they are missing from. One held over a stock's split or bonus is named the same way. Reading the run's days, Claude gets the positions themselves, with what each was last known to be worth, and the days the run's data did not hold; reading its trades, their legs. It gets at most the first five in the dates you ask about, always with how many there are, so ask about a shorter period to see the rest.

**A comparison reads each run over its own whole range.** Two runs of different dates are not like for like; ask for the days or trades of one period to compare that period.

It does not pull market data in bulk. An application does that through the feed API.

Every answer is a simulation of the past on saved data. StrategySpace places no orders. A figure that is unknown is null, never zero, and Claude is told to say "unknown" where it is.

Each call Claude makes is in the admin's audit log, with the tool, how it ended and how long it took. A call turned away because too many ran at once is not. A connection that is refused before it reaches a tool is in the log too, with why, at most once an hour for each reason; never its secret or token.

## Ask the admin for a connection

A connection is one Cloudflare service token, registered to your account. Ask the admin for one and say where you will use it, such as "Claude Code on my laptop".

1. The admin makes the token in Cloudflare and gives you its **Client ID** and its **Client Secret**. The secret is shown once.
2. The admin registers the Client ID on the Claude connections page, for your account.
3. You keep the secret where Claude reads it, and nowhere else: not in a chat, a document or a repository.

One token for each place you use Claude makes it easy to stop one without the others.

## Connect Claude Code

Claude Code runs in a terminal, in the desktop app's Code tab, or in an editor. Put the two values in your environment, for example in your shell's profile:

```bash
export SSP_MCP_CLIENT_ID='<the Client ID>'
export SSP_MCP_CLIENT_SECRET='<the Client Secret>'
```

Then add the server for your user. The single quotes keep `${…}` as written, so Claude Code reads the values from the environment each time and the secret stays out of its settings file:

```bash
claude mcp add-json --scope user strategy-space '{"type":"http","url":"https://strategyspace.beonedge.in/api/mcp","headers":{"CF-Access-Client-Id":"${SSP_MCP_CLIENT_ID}","CF-Access-Client-Secret":"${SSP_MCP_CLIENT_SECRET}"}}'
```

`claude mcp get strategy-space` says whether it connected. The admin's page shows the same command with your Client ID filled in, just after the connection is added.

## Connect claude.ai and the Claude apps

claude.ai and the Claude apps on desktop and phone connect from Anthropic's servers, not from your computer. This works once the admin has set the Access application to read the token from `Authorization`; ask first.

1. On claude.ai: Customize, Connectors, Add, Add custom connector, and the address `https://strategyspace.beonedge.in/api/mcp`.
2. Sign-in method: API key. Send as: "Authorization (no prefix)".
3. The value is one line: `{"cf-access-client-id": "<Client ID>", "cf-access-client-secret": "<Client Secret>"}`.

A connector added there also appears in Claude Code signed in to the same Claude account. On a Team or Enterprise plan one stored value serves every member, so such a connection must belong to an account whose work all of them may see.

Another MCP client works if it speaks Streamable HTTP and can send fixed headers.

## When a call is refused

A refusal before Claude reaches a tool comes from the door:

- **Cloudflare's own page, a 401 or 403 from Cloudflare:** the token is wrong, expired or not on the application. Ask the admin.
- **Claude Code says `needs-auth` and shows no tools:** that is how it shows a refusal at this door, and signing in there does not help. Claude may be switched off for everyone, the connection revoked or never registered, or your account disabled: the reasons below. Ask the admin, whose Claude connections page shows the switch and, for each connection, when it was last refused and why.
- **`access_required`:** the request carried no valid service token.
- **`mcp_off`:** the admin has switched Claude off for everyone.
- **`mcp_unknown_client`:** this Client ID is not registered, or the connection was revoked.
- **`account_disabled` or `password_change_required`:** your account is disabled, or has not yet changed its first password. Sign in to the dashboard first.

A tool that runs can still answer with an error, which Claude reads and can act on:

- **`bad_arguments`:** Claude asked wrongly; the message names the argument and, for a word it does not know, the words it does.
- **`not_found`:** there is no such item of yours, or it was not shared with you. The two read the same on purpose.
- **`conflict`:** the run is not done yet, so it has no results.
- **`validation_failed`:** the route refused what was asked, with each problem.
- **`spot_unknown`:** the spot is unknown at the second an option chain was asked for, so no strike is nearest it; another time may have one.
- **`busy`:** too many calls at once; it says how many seconds to wait. Two calls run at a time, over every connection together, and the others wait their turn for up to 30 seconds.
- **`too_large`:** the answer is over 48 KiB; the message says how to ask for less, such as a shorter date range.
- **`timed_out`:** the call took over 50 seconds.
- **`internal`:** the server failed; the request id lets the admin find the cause in its log.

## Stop a connection

- **Your own:** remove the server from Claude Code with `claude mcp remove strategy-space`, or the connector on claude.ai, and ask the admin to revoke it.
- **The admin, one connection:** Revoke on the Claude connections page. Its next call is refused.
- **The admin, everyone:** the "Claude may connect" switch off. Every call is refused at once, and nothing else changes.
- **At the edge:** deleting the token in Cloudflare stops it before it reaches StrategySpace.

On the test stack there is no Cloudflare: the server is on the box's loopback, and a registered Client ID alone opens it to anyone with a login on the box. See the test stack manual.

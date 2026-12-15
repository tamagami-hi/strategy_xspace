# Q307: the key form for M&M's, BAJAJ-AUTO's, GVT&D's and NAM-INDIA's options

Row 307, the local session's proposal for Q184 (round-5 answers: "The local session will propose a key form after reading how the registry keys those stocks' futures"). For the operator to answer. Part of tally E4 T10.

## What the registry does now

- **Their stock and futures keys spell the tradingsymbol as it stands.** On `beonedge` the registry (`/srv/data/STRATEGY_SPACE/registry/registry.v1.log`, 17,271 ids) holds 1 stock key and 8 futures keys for each of the four, expiries 2026-07-28 to 2027-02-23, for example `EQ:NSE:M&M` and `FUT:NFO:M&M:2026-12-29` ([data inventory](../../../feed/data-inventory.md) §5f, not committed yet). A candle `FUTURES` file keys them the same way from its header's tradingsymbol (`tests/unit/core/registry/candle_keys.rs:216`: `FUT:NFO:M&M:2026-11-24`), whatever its folder is called (`M_M`, `GVT_D`).
- **Their options have no key.** SID-5 spells a stock option `OPT:NFO:<tradingsymbol>:<expiry>:<strike paise>:<CE|PE>` (security-id-plan §2), but `is_stock_option_symbol` (`crates/ssp-core/src/registry/key.rs:362`) admits only capital letters and digits, so `candle_instruments::derivative_keys` leaves these four's option rows out as `no_key` (`stock_option`), and a strategy with an option leg on them is refused by name. Their FYERS chains exist: `CHAIN/NSE/M_M` 1,369 day files, `BAJAJ-AUTO` 1,771, `GVT_D` 129, `NAM-INDIA` 459.

## The proposal

A stock option's key spells its tradingsymbol exactly as the stock's own `EQ:` and `FUT:` keys do, `&` and `-` included: `OPT:NFO:M&M:2026-12-29:350000:CE`, `OPT:NFO:BAJAJ-AUTO:…`, `OPT:NFO:GVT&D:…`, `OPT:NFO:NAM-INDIA:…`. The gate becomes the one the stock's futures already pass: the tradingsymbol the candle header names for the stock. No key that exists changes, and no other underlying's keys change.

**Why it is yours to decide:** a registered key is kept for good (SID-3, rule 9), so its spelling cannot be taken back once these chains register.

**Meanwhile (as built):** the four's options stay `no_key`, and a strategy with an option leg on them is refused, naming why.

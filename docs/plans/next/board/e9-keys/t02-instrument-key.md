# E9 T2: `InstrumentKey`, its text form and its errors

**Task:** T2 of [E9](README.md). **Who:** the cloud agent. **Depends on:** nothing in code; it reads T1's `key_text` in one test. **Changes:** a new module `crates/ssp-core/src/instrument/` and its tests. Nothing calls it yet: T3 moves the engine's callers, and T4 to T8 the rest.

## What exists

- **`registry::key::Key`** (`crates/ssp-core/src/registry/key.rs:26-53`) is today's identity.
  - It holds a heap `String` for every stock kind (`Stock`, `StockFuture`, `StockOption`), and a 32-byte `Underlying` for an index (`archive/layout.rs:15-18`).
  - Its text form is `spelling()` (`key.rs:133-145`). `parse` (`key.rs:147-188`) asks the exchange classifier whether an `OPT`/`FUT` symbol is an index (`key.rs:165-177`), so a key's kind depends on the classifier (§9 Q3).
- **`Key` stays** until T9 deletes `registry/`. T2 adds `InstrumentKey` beside it and changes no caller.
- **Names that already exist elsewhere,** so always use the full path:
  - `crate::exchange::Exchange` (`Nse`, `Bse`) is the classifier's venue (`exchange.rs:1-5`);
  - `spec::document::OptionSide` is a document's `CE`/`PE`;
  - `archive::chain::columns::Side` is a chain's `Call`/`Put`.
- **Dates:** `results/table.rs:22` keeps the Unix epoch's Julian day, and `:107-118` convert days to dates and back. Reuse that arithmetic.

## What to build

1. **The module,** `crates/ssp-core/src/instrument/mod.rs`, declared `pub mod instrument;` in `crates/ssp-core/src/lib.rs`. It holds `pub mod error; pub mod key; pub mod symbol; pub mod text;` and re-exports `InstrumentKey`, `Kind`, `Exchange`, `OptionSide`, `Symbol` and `KeyError`. Everything is `pub`, so nothing is dead code before T3.
2. **`key.rs`.** `Kind`, `Exchange` and `OptionSide` derive `Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash`. `InstrumentKey` derives the README's list, `Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash`, and implements `Debug` by hand:
   - `pub enum Kind { Idx, Eq, Fut, Opt, Sfut, Sopt }`, with `pub fn prefix(self) -> &'static str` giving `IDX`, `EQ`, `FUT`, `OPT`, `SFUT`, `SOPT`.
   - `pub enum Exchange { Nse, Bse, Nfo, Bfo }`. It has:
     - `pub fn name(self) -> &'static str`;
     - `pub fn venue(self) -> crate::exchange::Exchange` (`Nse` and `Nfo` give `Nse`; `Bse` and `Bfo` give `Bse`);
     - `pub fn cash(venue)` and `pub fn derivatives(venue)`, the other way.
   - `pub enum OptionSide { None, Ce, Pe }`, with `From<archive::chain::columns::Side>` (`Call` gives `Ce`, `Put` gives `Pe`).
   - `pub struct InstrumentKey { kind: Kind, exchange: Exchange, name: Symbol, expiry: u16, strike_paise: u32, side: OptionSide }`, in exactly this field order, so the derived `Ord` is the documented order.
     - Its fields are private: a key is made only by `new` or `parse`, so every key has its kind's shape.
     - Its `Debug` prints the text form.
3. **`InstrumentKey::new(kind: Kind, exchange: Exchange, name: &str, expiry: Option<Date>, strike_paise: i64, side: OptionSide) -> Result<InstrumentKey, KeyError>`** checks each field and names the first that fails:

   | kind | exchange | expiry | strike_paise | side |
   |---|---|---|---|---|
   | `Idx`, `Eq` | `Nse` or `Bse` | `None` | 0 | `None` |
   | `Fut`, `Sfut` | `Nfo` or `Bfo` | `Some`, 1970-01-02 to 2149-06-06 | 0 | `None` |
   | `Opt`, `Sopt` | `Nfo` or `Bfo` | `Some`, 1970-01-02 to 2149-06-06 | 1 to 4,294,967,295 | `Ce` or `Pe` |

   - **Out of range:** an expiry or strike outside its range is `key_out_of_range`, naming `expiry` or `strike_paise`. The stored expiry is the date's day count since 1970-01-01, so 0 means none.
   - **Malformed:** any other mismatch in the table is `key_malformed`, naming its field. A name `Symbol::new` refuses keeps `Symbol`'s error.
   - **Accessors:** `kind()`, `exchange()`, `name() -> &str`, `expiry() -> Option<Date>`, `strike_paise() -> u32` (0 for none), `side()` and `venue()`.
4. **`symbol.rs`:** `pub struct Symbol`, deriving `Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash`, with a hand-written `Debug` that prints the name, and `Symbol::new(name: &str) -> Result<Symbol, KeyError>`.
   - **Accepted:** any non-empty UTF-8 of at most 15 bytes, holding no `:` and no NUL byte (SID-10).
   - **Refused:** empty, `:` or NUL is `key_malformed` naming `name`. Over 15 bytes is `key_out_of_range` naming `name`.
   - **Methods:** `as_str()` and `Display`.
   - **The layout** (README, settled):
     - `Symbol` is `[u8; 15]`, zero-padded, its length the place of the first zero byte. That is why NUL is refused.
     - The derived `Ord` is then byte order with a shorter prefix first, as text sorts.
     - `InstrumentKey` is 24 bytes, its fields in the README's order.
5. **`text.rs`:** `impl fmt::Display for InstrumentKey` and `InstrumentKey::parse(text: &str) -> Result<InstrumentKey, KeyError>`, exactly SID-3 as amended by SID-9 and SID-10:
   - **The forms:**
     - `IDX:<NSE|BSE>:<name>` and `EQ:<NSE|BSE>:<name>`;
     - `FUT:` or `SFUT:<NFO|BFO>:<name>:<YYYY-MM-DD>`;
     - `OPT:` or `SOPT:<NFO|BFO>:<name>:<YYYY-MM-DD>:<strike paise>:<CE|PE>`.
     - India VIX is `IDX:NSE:INDIAVIX`.
   - **Parsing is syntax only:**
     - **first, the one digit rule:** a non-empty text of decimal digits only (`72`, `1042`) is `KeyError::NumericId`, code `key_malformed`, before the kind is read. The feed's `parse_address` (T7) and the app (T7, T8) add no digit check of their own;
     - split on `:`;
     - an unknown first field is `key_unknown_kind`;
     - a field count other than the kind's (3, 4 or 6) is `key_malformed` naming `fields`;
     - the expiry must be ten characters, `YYYY-MM-DD`, a real date;
     - the strike must be decimal digits with no sign and no leading zero; a value over `u32::MAX` is `key_out_of_range` naming `strike_paise`;
     - the side must be `CE` or `PE`, upper case;
     - every other failure is `key_malformed` naming its field;
     - then `new`.
   - **Canonical text:** this makes the text form canonical, so `parse(t)?.to_string() == t` for every accepted `t`, and `parse(&k.to_string()) == Ok(k)` for every key.
6. **`error.rs`:** `#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)] pub enum KeyError`. Each message begins with its code:
   - `UnknownKind` (`key_unknown_kind`), a unit variant. Its message lists the six kinds. The API names the bad text through `ApiError::key_refused` (T7), with the field and the text;
   - `NumericId` (`key_malformed`), a unit variant: "key_malformed: a number is not a key; an instrument is named by its key, such as IDX:NSE:NIFTY" (step 5's digit rule);
   - `Malformed { field: &'static str }` (`key_malformed`);
   - `OutOfRange { field: &'static str }` (`key_out_of_range`);
   - `KindMismatch { name: Symbol, kind: Kind, index: bool }` (`key_kind_mismatch`). It carries the symbol and the kind given, not a built key, so a name the classifier lacks can be named where no key could be made (T3's `future_key`).

   `pub fn code(self) -> &'static str` gives the code alone. T3 uses it as an event reason.
7. **`InstrumentKey::check_kind(&self) -> Result<(), KeyError>`** is where a key meets the classifier (KQ2).
   - `exchange_of(UnderlyingKind::Index, name)` (`exchange.rs:51-60`) must be `Some` for `Idx`, `Fut` and `Opt`, and `None` for `Eq`, `Sfut` and `Sopt`.
   - Otherwise it is `KindMismatch { name, kind, index }`, with `index` set to what the classifier says. The message names the kind and the name and says whether the classifier holds the name as an index.
   - Nothing calls it in T2. T7 calls it on API input (`key_refused`). No strategy check calls it: a strategy document names no key.
8. **The fixture keys file,** `tests/fixtures/keys/fixture_keys.txt`: every key of the five golden registries (`tests/fixtures/registry/registry.v1*.log`), one per line, written by T1's `crate::backtest::support::golden::key_text`.
   - **Order:** by file name, then by id.
   - **Writing:** the test that compares it rewrites it when `SSP_WRITE_FIXTURE_KEYS` is set.
   - **Why a file:** this list outlives the registry, so the round-trip test keeps working after T9.

## Tests

Each file is wired from its source with `#[cfg(test)] #[path = "../../../../tests/unit/core/instrument/<file>.rs"] mod tests;`.

**Seeing them fail first:** write the module first as stubs that compile, then see each test fail on its assertion, then build the real code. The stubs are: `parse` returning `Err(KeyError::UnknownKind)`; `Display` writing nothing; `Symbol` holding a length byte; and `new` and `check_kind` returning `Ok`. The commit body names which stub each test failed against.

| test | file | the failing control |
|---|---|---|
| `every_fixture_key_prints_back_to_its_own_text` | `tests/unit/core/instrument/text.rs` | the `parse` stub |
| `the_fixture_keys_file_lists_every_key_of_the_golden_registries` | `text.rs` | Delete one line of `fixture_keys.txt` and see it fail naming the key. Restore it. |
| `the_readme_examples_parse_to_their_fields`: `IDX:NSE:NIFTY`, `IDX:NSE:INDIAVIX`, `EQ:NSE:M&M`, `FUT:NFO:NIFTY:2026-11-27`, `OPT:NFO:NIFTY:2026-11-03:2420000:CE`, `SFUT:BFO:INFY:2026-11-26`, `SOPT:NFO:M&M:2026-12-29:350000:CE`, each field checked | `text.rs` | the `parse` stub |
| `the_four_symbols_with_and_or_dash_round_trip`: `M&M`, `BAJAJ-AUTO`, `GVT&D`, `NAM-INDIA`, each as `EQ`, `SFUT` and `SOPT` | `text.rs` | the `Display` stub |
| `a_text_not_written_as_a_key_writes_it_is_refused_naming_its_field`: `0420000` and `+420000` (strike_paise), `ce` (side), `2026-1-03` (expiry), `OPT:NSE:…` (exchange), `EQ:NSE:A:B` (fields) | `text.rs` | `parse` accepting a leading zero |
| `an_unknown_kind_is_key_unknown_kind`: `BOND:NSE:X` | `text.rs` | `parse` reading every unknown kind as `EQ` |
| `an_all_digits_text_is_malformed_before_its_kind`: `72` and `1042` give `NumericId`, code `key_malformed`, its message saying a key is wanted | `text.rs` | the `parse` stub (`UnknownKind`) |
| `a_name_of_sixteen_bytes_is_out_of_range_naming_name` | `tests/unit/core/instrument/symbol.rs` | the length check moved to 16 |
| `an_empty_name_a_colon_or_a_nul_is_malformed_naming_name` | `symbol.rs` | `Symbol::new` returning `Ok` |
| `a_name_of_fifteen_bytes_and_a_multi_byte_name_are_kept_whole` (`ABCDEFGHIJKLMNO`, `NIFTYÉ`) | `symbol.rs` | the length check moved to 14 |
| `an_instrument_key_is_at_most_24_bytes`: `assert!(size_of::<InstrumentKey>() <= 24)` | `tests/unit/core/instrument/key.rs` | the length-byte stub (28 bytes) |
| `keys_sort_by_kind_exchange_name_expiry_strike_and_side`: a list in the documented order, reversed, then sorted, must equal the list. The list holds `IDX` < `EQ` < `FUT` < `OPT` < `SFUT` < `SOPT`; `NSE` < `BSE` < `NFO` < `BFO`; `NIFTY` < `NIFTYNXT50`; strike 99,000 < 100,000 (text order would differ); `None` < `CE` < `PE`. | `key.rs` | Swap `expiry` and `strike_paise` in the struct and see it fail. |
| `each_kind_refuses_the_fields_it_does_not_have`: the table of step 3, one wrong field at a time | `key.rs` | the `new` stub |
| `an_expiry_or_strike_past_its_width_is_out_of_range_naming_it`: 1970-01-01, 2149-06-07, 0 and 4,294,967,296 | `key.rs` | the `new` stub |
| `the_classifier_refuses_an_index_kind_on_a_stock_and_a_stock_kind_on_an_index`: `OPT:NFO:RELIANCE:…` and `SOPT:NFO:NIFTY:…` refused, each `KindMismatch` naming its symbol and kind; `IDX:NSE:INDIAVIX`, `FUT:BFO:SENSEX:…` and `EQ:NSE:M&M` pass | `key.rs` | the `check_kind` stub |

## Acceptance

- `crates/ssp-core/src/instrument/` holds `mod.rs`, `key.rs`, `symbol.rs`, `text.rs` and `error.rs`, each under 400 lines, with no comments and no `#[allow]`.
- Every line of `tests/fixtures/keys/fixture_keys.txt` round-trips. The README's acceptance 5 holds: the four SID-10 symbols round-trip, and a 16-byte name, an empty name and a name with `:` are refused by name.
- `size_of::<InstrumentKey>()` is at most 24, with `Symbol` a zero-padded `[u8; 15]`.
- No file outside `instrument/`, `lib.rs`, `tests/unit/core/instrument/` and `tests/fixtures/keys/` changes. `registry::key::Key` is untouched.
- T1's goldens and the workspace's tests, clippy and fmt pass.

## Out of scope

- **Callers:** View, sim, spec and backtest (T3); stored files (T4); the store and `DayKeys` (T5); scan records (T6); the feed (T7); the API and dashboard (T8).
- **Serde:** no `Serialize` or `Deserialize` for `InstrumentKey` until a task needs one; T4 writes `to_string()`.
- **T9:** deletes `the_fixture_keys_file_lists_every_key_of_the_golden_registries` with the registry logs, and T1's `key_text` with it. The keys file, now the frozen list, and the round-trip test stay.

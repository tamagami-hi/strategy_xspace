# Row 44's questions (rows 226 to 235)

The questions the build of row 44 (J1 to J10, [round-6 answers 2](round-6-answers-2.md)) met, for the operator and the local session. Each row says what the build does meanwhile; none is decided in code (rule 18). The next row is 236.

## Stock-option rows (J1 to J3, ENG-13)
- **Q226: a database that already ran the old migration 0018.** 0018 now only widens the kind checks and adds `basis` to `charge_rates`' unique key (the stamp duty rows on premium and on delivery both start on 2020-07-01). Its checksum changed, so a database that applied the old 0018 (a local one, or the test stack if round 6 reached it) refuses to start: sqlx reports "migration 18 was previously applied but has been modified". Either (a) set `_sqlx_migrations.checksum` for version 18 to the new file's SHA-384 (`55ce7c2a…05ba9d1a`), delete the `stock_option` rows of `charge_rates` and `lot_sizes`, and swap the key by hand; or (b) recreate that database. Meanwhile: nothing in `release_manager` handles it; CI and the journeys use fresh databases.
- **Q227: NSE days already read.** An NSE file read before J3 is not read again while its SHA-256 is unchanged, so its days gain no OPTSTK lots. Re-read them once? Meanwhile: not re-read.
- **Q228: stock futures held to expiry.** They are settled by delivery too, but are still charged as cash settlement. Charge them as SIM-6 now charges a stock option? Meanwhile: cash settlement.
- **Q229: stock-option rows entered by hand.** Rows the admin enters on Lot sizes and Charges are not held back until `stock_option_rows_seeded` is set. Hold them too? Meanwhile: taken as entered.

## Candles (J4, J5)
- **Q230: India VIX on an index candle day.** An index strategy whose VIX `origin` is empty or its own name still reads its chain file's VIX column (the same FYERS series); only one that names another index reads the `INDIAVIX` file. Should every candle run read the `INDIAVIX` file? Meanwhile: as described, which keeps every stored result.
- **Q231: a missing India VIX minute on a stock strategy.** Inside a day the `INDIAVIX` file holds, a minute it lacks reads the previous minute's value (Q187's reading, without look-ahead), while the chain's VIX column gives unknown. Keep it? Meanwhile: kept.
- **Q232: `volume_unknown`.** A stock's day whose `EQUITY` file lacks the stock gives a new event kind, `volume_unknown`, naming why its spot VWAP and bar volume are unknown. Keep the new kind? Meanwhile: kept.

## Attribution (J8)
- **Q233: a stock and its options in attribution and margin.** J8 now decides whether a leg is an index's by the exchange classifier, not by an all-capitals name, so INFY's per-second legs read the stocks matrix (a fix past J8's letter, kept). Still open: `Holding::instrument()` calls every option an index option and margin's `kind_of` calls every option position an index's, and on candles a stock's own options read its chain only when the name is capitals and digits (M&M reads `no_minute_file`). Fix both? Meanwhile: as described.

## The replay (J9, J10)
- **Q234: another date in a hybrid run's replay.** The picker lists only the days of the clicked day's source; a date picked there is not checked against the run's daily row. Checking it needs the run's id in `POST /replays`. Add it? Meanwhile: not checked.
- **Q235: the `filter_not_applied` stamp.** On a per-second day that is not the run's first, the replay stamps the event at that day's midnight; the run stamps it once, at its first day's midnight. Keep? Meanwhile: each replayed day's own midnight.

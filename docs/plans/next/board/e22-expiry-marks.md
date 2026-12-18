# E22: expiry days marked in the day pickers

The operator's request of 2026-12-18: "in the replay or any other day selection based on the data the we have make a color indicator for the expiry days." Track `expirymark` builds task 1.

## Task 1 (`expirymark`): expiry days marked in the day pickers

**What an expiry day is:** a day whose own option chain expires that day, its nearest expiry equal to its date (DTE 0). It comes from the data, never from the weekday, since holidays move expiries and NIFTY's weekday changed in 2025. A day with no chain, or whose chain cannot be read, gets no mark. Each picker reads its own underlying, so SENSEX's days carry SENSEX's expiries.

**Where the expiry comes from:**
- a seconds day: `GET /market/days`'s `expiry`, the archive chain's header;
- a candle day: `GET /market/candle-days`'s new `expiry`, the candle chain's header (`expiry_date`), left out when there is no chain or its header is refused;
- a day only the minutes hold, on the home's calendar: `GET /market/days`'s new `minute_expiries`, so the calendar keeps its one read (D6's budget).

**How it looks:** one shared part, `components/ExpiryMark`: a ◆ in `--color-expiry` (the palette's violet, readable on every surface in both themes), titled "Expiry day", with "expiry day" in the day's name; a month calendar also rings the day in that colour, and a legend or key line names it. Desktop at 1280, no `px`.

**The pickers:** the replay's day bar and the simulator's opener (`DaySelect`), the simulator's time bar (`TimeBar`), the builder's option chain panel, run setup's archive calendars (`DayCalendar`) and the home's data calendar. Left out: the hold-out's from and to (free date fields that list no day), admin tables and the results' day filters.

**As built.** `ssp-core::candles::calendar::chain_expiries` reads each candle chain day's header; `ssp-app` keeps what it read in `http::chain_expiries` until it stops, so `candle-days` (indices and stocks) and `days`'s `minute_expiries` read a header once. Every picker marks a day by `isExpiryDay(date, expiry)`, and [dashboard](../dashboard.md) §2's rule 13 describes it; [http-api](../http-api.md) §8 names the fields.

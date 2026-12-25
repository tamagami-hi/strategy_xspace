# Indian market costs and contract facts: a reference

**Status: reference, researched 2026-10-29 by a research agent. Seeds the admin's lot-size and charge tables, every row marked unverified until the operator confirms it (RULES.md rule 7). Facts from outside; the decisions that use them are in [decisions.md](../decisions.md).**

**Conventions.** Rates are per side unless a row says otherwise. ₹/cr is rupees per crore (₹1 crore = ₹1,00,00,000), so ₹10/cr = 0.0001%. Options charges are on premium turnover (premium × quantity) unless a row says otherwise. "Checked" is the date the source was read. A row marked "(unverified: secondary source)" rests on a broker or press page, not on an exchange, SEBI or Government text. Where nothing official was found the row says "not found".

## Changes inside the backtest window (2026-07-23 to 2026-10-29)

- **No change to any charge or tax rate was found inside the window.** The last changes before it: NSE transaction charge and IPFT split on 2026-03-01; STT on F&O on 2026-04-01.
- **NSE index lot sizes did not change.** NIFTY 65, BANKNIFTY 30, FINNIFTY 60 and MIDCPNIFTY 120 held for every contract traded in the window. BSE SENSEX stayed 20 and BANKEX 30.
- **Announced inside the window, effective after it:** SENSEX lot 20 → 25 from 2026-10-30, for January 2027 and later expiries (BSE notice 20260930-58).
- **Stock F&O lot revisions took effect on 2026-10-28** (NSE/FAOP/76657 of 2026-09-30). Downward revisions apply to November 2026 and later expiries; upward and non-multiple revisions apply to January 2027 and later.
- **Closing Auction Session (CAS) from 2026-08-03.** The F&O segment now trades 09:15 to 15:40, not 15:30. Cash CTS in F&O stocks ends at 15:15. Expiry settlement prices now come from CAS closing prices.
- **Pre-open restructured from 2026-09-07,** for cash and for F&O futures.
- **NSE quantity freeze limits** were revised on 2026-09-01 (unchanged values) and on 2026-10-05 (raised).
- **Announced inside the window, effective 2026-12-07:** CAS moves to 15:30 to 15:40 and derivatives trade to 15:45. Expiring index contracts stop at 15:30 on expiry day. Settlement prices go back to the VWAP of the last 30 minutes of CTS (SEBI circular of 2026-10-15).

## 1. Securities Transaction Tax (STT)

Statute: Finance (No. 2) Act 2004, section 98, as amended. The rates are identical on NSE and BSE.

| value | applies to | effective from | source | checked |
| --- | --- | --- | --- | --- |
| 0.15% of premium, seller | sale of an option (index or stock) | 2026-04-01 | [Finance Act 2026 (No. 4 of 2026)](https://egazette.gov.in/WriteReadData/2026/271439.pdf) s.159, assent 2026-03-30; [NSE/FATAX/73524](https://nsearchives.nseindia.com/content/circulars/FATAX73524.pdf); [BSE 20260331-7](https://www.bseindia.com/downloads/UploadDocs/Notices/20260331-7/20260331-7.pdf) | 2026-10-29 |
| 0.10% of premium, seller | same | 2024-10-01 to 2026-03-31 | Finance (No. 2) Act 2024 (assent 2024-08-16); [NSE/FATAX/63809](https://nsearchives.nseindia.com/content/circulars/FATAX63809.pdf) | 2026-10-29 |
| 0.0625% of premium, seller | same | until 2024-09-30 | [NSE/FATAX/63809](https://nsearchives.nseindia.com/content/circulars/FATAX63809.pdf) | 2026-10-29 |
| 0.15%, purchaser | option exercised (in the money at expiry), on intrinsic value | 2026-04-01 | as the 2026-04-01 row | 2026-10-29 |
| 0.125%, purchaser | same | until 2026-03-31 (not changed on 2024-10-01) | [NSE/FATAX/63809](https://nsearchives.nseindia.com/content/circulars/FATAX63809.pdf), [NSE/FATAX/73524](https://nsearchives.nseindia.com/content/circulars/FATAX73524.pdf) | 2026-10-29 |
| 0.1% of settlement price × quantity, each side | stock option in the money at expiry, settled by delivery of shares (a long exercised and a short assigned both pay); no exercise STT on intrinsic value; a stock future held to expiry, settled by delivery likewise (Q228) | July 2018, when NSE set it (seeded from 2018-07-01) | [Business Standard 2018-08-28](https://www.business-standard.com/amp/article/pti-stories/physical-settlement-in-f-o-to-attract-0-10-stt-cbdt-tells-hc-118082800601_1.html) (the CBDT to the Bombay High Court) and [2018-08-29](https://business-standard.com/article/markets/hc-upholds-nse-s-move-to-levy-higher-stt-on-physically-settled-contracts-118082900032_1.html) (the court upholds NSE's levy); [PhillipCapital's FAQ](https://m.phillipcapital.in/uploads/pdf/regulatory/FAQs%20-%20Physcially%20settled%20Equity%20Derivatives.pdf) on physically settled equity derivatives (unverified: secondary sources) | cited by round 6's answers, 2026-12-14; not read here |
| 0.05% of traded value, seller | sale of a future (index or stock) | 2026-04-01 | as the 2026-04-01 row | 2026-10-29 |
| 0.02%, seller | same | 2024-10-01 to 2026-03-31 | [NSE/FATAX/63809](https://nsearchives.nseindia.com/content/circulars/FATAX63809.pdf) | 2026-10-29 |
| 0.0125%, seller | same | until 2024-09-30 | same | 2026-10-29 |
| 0.025%, seller | equity sold intraday (not settled by delivery) | unchanged through 2024-10-01 to 2026-10-29 (origin date not checked) | NSE/FATAX/63809 and 73524, both "No change" | 2026-10-29 |
| 0.1%, buyer and seller | equity settled by delivery | unchanged through the same period | same | 2026-10-29 |

**Notes on STT**

- **No change in 2025.** NSE's STT circular series runs from 2/2024 (Sept 2024) straight to 02/2026 (March 2026), so the Finance Act 2025 changed nothing. This is an inference from that numbering; no 2025 text was read.
- **The base for exercised options is ambiguous.** NSE's [STT page](https://www.nseindia.com/static/products-services/equity-derivatives-securities-transaction-tax) defines it as "intrinsic value (being the difference between the settlement price and the strike price)". Its procedure note on the same page says STT on final exercise "is levied on settlement price". Both are listed here. The definition, not the procedure note, matches the statute's wording, and the operator chose it on 2026-11-03 (the engine's SIM-6).
- **How NSE values a trade for STT:** futures at the traded price, options at the premium.
- **A stock option is settled by delivery** (the engine's SIM-6 as restated, Q216). In the money at expiry, the shares change hands at the settlement price, and each side pays the equity delivery rate on settlement price × quantity; the purchaser of the shares pays stamp duty as for equity delivery (§4). A stock future held to expiry is delivered the same way (SIM-6 restated on 2026-12-14, Q228): each side pays the delivery rate on settlement price × quantity and the long, the purchaser, stamp duty. Index options and index futures settle in cash; index options keep the exercise rate on intrinsic value. **Open:** no exchange text read so far says whether the exercise STT is also charged on top of the delivery rate; the seeded rows charge the delivery rate alone. NSE's own circular has not been read; it is to be read before the live deploy and the rows corrected if it differs.

## 2. Exchange transaction charges

**The uniform structure.** [SEBI/HO/MRD/TPD-1/P/CIR/2024/92](https://www.sebi.gov.in/legal/circulars/jul-2024/charges-levied-by-market-infrastructure-institutions-true-to-label_84506.html) ("True to Label", 2024-07-01) made charges uniform for all members from 2024-10-01. Before that date both exchanges charged on monthly-volume slabs ([NSE/FA/56129](https://archives.nseindia.com/content/circulars/FA56129.pdf); [BSE 20240430-42](https://www.bseindia.com/markets/MarketInfo/DispNewNoticesCirculars.aspx?page=20240430-42)).

**NSE, ₹/cr each side.** The 2026-03-01 change moved IPFT money into transaction charges, so the total is unchanged.

| value | applies to | effective from | source | checked |
| --- | --- | --- | --- | --- |
| ₹306.99/cr (0.0030699%) + IPFT ₹0.01/cr = ₹307 | cash market, intraday and delivery | 2026-03-01 | [NSE/FA/73061](https://nsearchives.nseindia.com/content/circulars/FA73061.pdf) | 2026-10-29 |
| ₹297/cr + IPFT ₹10/cr = ₹307 | same | 2024-10-01 to 2026-02-28 | NSE/FA/73061 ("existing") and NSE/FA/64323 of 2024-09-27, also listed as NSE/FA/64232 ([TeamLease](https://teamleaseregtech.com/updates/article/35552/nse-issued-the-revised-in-transaction-charges); the two sources disagree on the number) | 2026-10-29 |
| ₹182.99/cr (0.0018299%) + IPFT ₹0.01/cr = ₹183 | equity futures, index and stock | 2026-03-01 | NSE/FA/73061 | 2026-10-29 |
| ₹173/cr + IPFT ₹10/cr = ₹183 | same | 2024-10-01 to 2026-02-28 | NSE/FA/73061, NSE/FA/64323 | 2026-10-29 |
| ₹3,552.99/cr of premium (0.0355299%) + IPFT ₹0.01/cr = ₹3,553 | equity options, index and stock | 2026-03-01 | NSE/FA/73061 | 2026-10-29 |
| ₹3,503/cr of premium + IPFT ₹50/cr = ₹3,553 | same | 2024-10-01 to 2026-02-28 | NSE/FA/73061, NSE/FA/64323 | 2026-10-29 |

**NSE cross-checks**

- **IPFT history.** IPFT was ₹0.01/cr until 2023-03-31. It was then ₹10/cr (cash, futures) and ₹50/cr (options premium) from 2023-04-01 ([NSE/FA/56129](https://archives.nseindia.com/content/circulars/FA56129.pdf)). It went back to ₹0.01/cr on 2026-03-01.
- **[Zerodha](https://zerodha.com/charges/)** lists NSE at 0.00307% / 0.00183% / 0.03553%, plus IPFT ₹0.01/cr + GST. It shows the per-crore total, not the 306.99 / 182.99 / 3,552.99 split.
- **[Dhan](https://dhan.co/pricing/)** lists cash at 0.0030699% plus IPFT 0.0000001%, which matches the circular exactly.

**BSE**

| value | applies to | effective from | source | checked |
| --- | --- | --- | --- | --- |
| ₹3,250/cr of premium | SENSEX options and BANKEX options, all expiries | 2024-10-01 | [BSE 20240927-37](https://www.bseindia.com/markets/MarketInfo/DispNewNoticesCirculars.aspx?page=20240927-37) | 2026-10-29 |
| ₹500/cr of premium | SENSEX 50 options, stock options | continued unchanged on 2024-10-01 | same | 2026-10-29 |
| nil | index futures, stock futures | same | same | 2026-10-29 |
| ₹375/cr, flat | equity cash, groups A, B and non-exclusive scrips | 2022-12-01 | [BSE 20221109-7](https://www.bseindia.com/markets/MarketInfo/DispNewNoticesCirculars.aspx?page=20221109-7); [BSE equity fees page](https://www.bseindia.com/static/members/tfequity) | 2026-10-29 |

**No later BSE revision was found.** BSE's [derivatives fees page](https://www.bseindia.com/static/members/TFDerivative.aspx), read 2026-10-29, lists notices only up to 20240927-37. Zerodha shows BSE options at 0.0325% and futures at 0%.

## 3. SEBI turnover fee, IPFT, clearing charges

| value | applies to | effective from | source | checked |
| --- | --- | --- | --- | --- |
| ₹10/cr (0.0001%) of turnover | all trades in cash and equity derivatives (see the note for options) | 2019-04-01 | SEBI (Payment of Fees) (Amendment) Regulations 2019, SEBI/L.A.D.-N.R.O./G.N./2019/03 ([text](https://taxguru.in/sebi/sebi-payment-of-fees-amendment-regulations-2019.html)); [NSE levies page](https://www.nseindia.com/static/invest/first-time-investor-sebi-turnover-fees-stt-other-levies) | 2026-10-29 |
| ₹0.01/cr each side (NSE IPFT) | NSE cash, futures, options premium | 2026-03-01 | [NSE/FA/73061](https://nsearchives.nseindia.com/content/circulars/FA73061.pdf) | 2026-10-29 |
| not found | a BSE investor-protection levy passed to clients | - | - | 2026-10-29 |
| none found | NSE clearing charges to clients (absent from NSE, Zerodha and Dhan schedules) | - | - | 2026-10-29 |
| ₹0.02 per trade + GST (unverified: secondary source) | BSE equity segment clearing | not found | [Pinnacle schedule of 2024-10-01](https://www.pinnacletrades.com/pdf/Charges01-10-2024.pdf) | 2026-10-29 |

**Notes**

- **Options turnover for the SEBI fee.** The regulation defines it as premium, plus the notional value of contracts exercised or assigned. The regulation charges the fee to the broker. Zerodha and Dhan pass on ₹10/cr. Whether they also bill the exercised notional to the client was not found.

## 4. Stamp duty (buyer side only)

Indian Stamp Act 1899 as amended by the Finance Act 2019 (No. 7 of 2019). It is collected by the clearing corporations from 2020-07-01.

| value | applies to | effective from | source | checked |
| --- | --- | --- | --- | --- |
| 0.015% (₹1,500/cr) | equity delivery, buyer | 2020-07-01 | [NSE stamp duty page](https://www.nseindia.com/static/invest/first-time-investor-stamp-duty-charges-taxes); [SEBI FAQ](https://www.sebi.gov.in/sebi_data/faqfiles/dec-2021/1639980911330.pdf); [PIB 2020-06-30](https://www.pib.gov.in/PressReleaseIframePage.aspx?PRID=1635399) | 2026-10-29 |
| 0.003% (₹300/cr) | equity intraday (non-delivery), buyer | 2020-07-01 | same | 2026-10-29 |
| 0.002% (₹200/cr) | equity futures, buyer | 2020-07-01 | same | 2026-10-29 |
| 0.003% (₹300/cr), on premium | equity options, buyer | 2020-07-01 | same for the rate; premium as the base per Zerodha (unverified: secondary source) | 2026-10-29 |
| 0.015% (₹1,500/cr) of settlement price × quantity | the purchaser of the shares delivered on a stock option in the money or a stock future held to expiry, as equity delivery | 2020-07-01 | the equity delivery row's sources for the rate; delivery per [PhillipCapital's FAQ](https://m.phillipcapital.in/uploads/pdf/regulatory/FAQs%20-%20Physcially%20settled%20Equity%20Derivatives.pdf) (unverified: secondary source) | cited by round 6's answers, 2026-12-14; not read here |

**No change since 2020-07-01 was found.** NSE's levies page, updated 2026-04-17, lists the same rates.

## 5. GST

| value | applies to | effective from | source | checked |
| --- | --- | --- | --- | --- |
| 18% | brokerage + exchange transaction charges + SEBI fee + NSE IPFT (+ clearing charges where levied) | in force throughout 2024-10-01 to 2026-10-29 | 18% stayed the standard rate in the 2025-09-22 rationalisation ([GST Council, 56th meeting](https://gstcouncil.gov.in/sites/default/files/2025-09/press_release_press_information_bureau_0.pdf)); the components are per [Zerodha](https://zerodha.com/charges/) and [Dhan](https://dhan.co/pricing/) (unverified: secondary source) | 2026-10-29 |
| none | STT and stamp duty, which are taxes, not services | - | Zerodha and Dhan GST bases exclude them (unverified: secondary source) | 2026-10-29 |

## 6. Brokerage (a per-broker, per-user setting, never a market rate)

| value | applies to | effective from | source | checked |
| --- | --- | --- | --- | --- |
| ₹0 | Zerodha equity delivery | not stated | [zerodha.com/charges](https://zerodha.com/charges/) | 2026-10-29 |
| lower of 0.03% or ₹20 per executed order | Zerodha equity intraday; Zerodha futures | not stated | same | 2026-10-29 |
| flat ₹20 per executed order | Zerodha options | not stated | same | 2026-10-29 |
| ₹0 | Dhan equity delivery | not stated | [dhan.co/pricing](https://dhan.co/pricing/) | 2026-10-29 |
| lower of ₹20 or 0.03% per executed order | Dhan equity intraday | not stated | same | 2026-10-29 |
| ₹20 per executed order | Dhan F&O; also each expired, exercised or assigned option | not stated | same | 2026-10-29 |
| 0.10% of contract value + exchange charges | Dhan physically delivered stock derivatives | not stated | same | 2026-10-29 |

## 7. Lot sizes

**SEBI rule.** [SEBI/HO/MRD/TPD-1/P/CIR/2024/132](https://nsearchives.nseindia.com/content/circulars/FAOP64625.pdf) (2024-10-01, cited in NSE/FAOP/64625) sets two conditions. An index contract is worth at least ₹15 lakh when introduced, and on each review its lot is set so the contract value is ₹15–20 lakh. Reviews are periodic, under SEBI/HO/MRD-PoD2/CIR/P/2024/00181 (2024-12-30). Each uses a one-month average close: March, then September.

**The lot is a property of the contract, not the date.** At a change, old-lot and new-lot contracts trade side by side. The "first contract" column below is the rule the admin table needs.

| value | applies to | effective from (first contract affected) | source | checked |
| --- | --- | --- | --- | --- |
| 25 → 75 | NIFTY | contracts introduced from 2024-11-20. Last 25-lot weekly 2024-12-19, first 75-lot weekly 2025-01-02. Last 25-lot monthly 2025-01-30, first 75-lot 2025-02-27. Long-dated converted 2024-12-26 EOD | [NSE/FAOP/64625](https://nsearchives.nseindia.com/content/circulars/FAOP64625.pdf) | 2026-10-29 |
| 75 → 65 | NIFTY | circular in force 2025-10-28 EOD. Last 75-lot weekly 2025-12-23, first 65-lot weekly 2026-01-06. First 65-lot monthly 2026-01-27. Quarterly and half-yearly converted 2025-12-30 EOD | [NSE/FAOP/70616](https://nsearchives.nseindia.com/content/circulars/FAOP70616.pdf) | 2026-10-29 |
| 15 → 30 | BANKNIFTY | introduced from 2024-11-20. Last 15-lot monthly 2025-01-29, first 30-lot 2025-02-26, as printed. NSE/FAOP/65336 later moved these to 2025-01-30 and 2025-02-27. Quarterly converted 2024-12-24 EOD | NSE/FAOP/64625 | 2026-10-29 |
| 30 → 35 | BANKNIFTY | circular in force 2025-04-25. April, May and June 2025 monthlies kept 30. First 35-lot monthly 2025-07-31. Quarterlies traded from 2025-04-25 carry 35 | [NSE/FAOP/67372](https://nsearchives.nseindia.com/content/circulars/FAOP67372.pdf) | 2026-10-29 |
| 35 → 30 | BANKNIFTY | last 35-lot monthly 2025-12-30, first 30-lot 2026-01-27. Quarterly converted 2025-12-30 EOD | NSE/FAOP/70616 | 2026-10-29 |
| 25 → 65 | FINNIFTY | introduced from 2024-11-20. Last old monthly 2025-01-28, re-dated 2025-01-30. First new 2025-02-25, re-dated 2025-02-27 | NSE/FAOP/64625, [NSE/FAOP/65336](https://nsearchives.nseindia.com/content/circulars/FAOP65336.pdf) | 2026-10-29 |
| 65 → 60 | FINNIFTY | first 60-lot monthly 2026-01-27 | NSE/FAOP/70616 | 2026-10-29 |
| 50 → 120 | MIDCPNIFTY | introduced from 2024-11-20. Last old monthly 2025-01-27, re-dated 2025-01-30. First new 2025-02-24, re-dated 2025-02-27 | NSE/FAOP/64625, NSE/FAOP/65336 | 2026-10-29 |
| 120 → 140 | MIDCPNIFTY | first 140-lot monthly 2025-07-31 | NSE/FAOP/67372 | 2026-10-29 |
| 140 → 120 | MIDCPNIFTY | first 120-lot monthly 2026-01-27 | NSE/FAOP/70616 | 2026-10-29 |
| 65 / 30 / 60 / 120, unchanged | NIFTY / BANKNIFTY / FINNIFTY / MIDCPNIFTY | unchanged in the March 2026 and September 2026 reviews | [fo_mktlots_30032026.csv](https://nsearchives.nseindia.com/content/fo/fo_mktlots_30032026.csv); [fo_mktlots.csv](https://nsearchives.nseindia.com/content/fo/fo_mktlots.csv) (Nov-26 to Dec-30 contracts) | 2026-10-29 |
| 10 → 20 | SENSEX | contracts introduced after 2024-11-20. Weekly contracts up to 2025-01-03 kept 10, "weekly contracts of January 10, 2025, and beyond" carry 20. Nov 2024 to Jan 2025 monthlies kept 10. Long-dated converted 2024-12-27 EOD | [BSE 20241021-13](https://www.bseindia.com/markets/MarketInfo/DispNewNoticesCirculars.aspx?page=20241021-13) | 2026-10-29 |
| first 20-lot weekly 2025-01-07, after BSE's move to Tuesday (unverified: secondary source) | SENSEX | - | [ICICI Direct FAQ](https://www.icicidirect.com/faqs/fno/what-is-the-revised-lot-size-for-indices) | 2026-10-29 |
| 20 → 25 | SENSEX | 2026-10-30, for January 2027 and later expiries; Nov and Dec 2026 keep 20 | [BSE 20260930-58](https://www.bseindia.com/downloads/UploadDocs/Notices/20260930-58/20260930-58.pdf) (says "1 index revised upwards"); that it is SENSEX at 25 is from [Zerodha](https://zerodha.com/marketintel/bulletin/460276/revision-in-market-lot-of-derivative-contracts-on-indices-from-october-30-2026) and [FYERS](https://fyers.in/notice-board/revision-in-market-lot-sizes-for-stock-and-index-derivative-contracts-on-nse-and-bse) (unverified: secondary source) | 2026-10-29 |
| 15 → 30 | BANKEX | monthly contracts generated after 2024-11-20; Nov 2024 to Jan 2025 monthlies kept 15 | BSE 20241021-13 | 2026-10-29 |
| 30, unchanged since | BANKEX | - | [BSE 20250401-8](https://www.bseindia.com/markets/MarketInfo/DispNewNoticesCirculars.aspx?page=20250401-8) shows 2 indices unchanged; current value per [Zerodha support](https://support.zerodha.com/category/trading-and-markets/trading-faqs/f-otrading/articles/lot-size-for-index-derivatives) (unverified: secondary source) | 2026-10-29 |

**Earlier NIFTY revision.** Before the window of interest, NIFTY went 50 → 25 for contracts from 2024-04-26 ([NSE/FAOP/61415](https://nsearchives.nseindia.com/content/circulars/FAOP61415.pdf)).

**Older index lot sizes, measured (2026-12-25).** Not from circulars: each is the largest multiple of 5 that divides at least 97% of the open interest of every fifth minute, over all strikes of the nearest expiry, in FYERS' minute chains on one day of that expiry. An exchange counts open interest in whole lots.

| index | lot, from the expiry of | expiries read |
| --- | --- | --- |
| BANKNIFTY | 40 from 2018-10-11, 20 from 2018-11-01, 25 from 2020-07-30, 15 from 2023-07-27, 30 from 2025-02-27 | 345 |
| FINNIFTY | 40 from 2021-01-14, 25 from 2024-07-30 | 228 |
| MIDCPNIFTY | 75 from 2022-09-06, 50 from 2024-07-29, 120 from 2025-02-27 | 109 |
| BANKEX | 15 from 2023-10-06 | 85 |

- **Why it can be trusted:** the same method finds every change known from the circulars above at the same expiry: NIFTY's 50, 25, 75, 25 (2025-01-30), 75 and 65 over 416 expiries, SENSEX's 10 and 20 over 176, BANKNIFTY's 30, 35 and 30, FINNIFTY's 65 and 60, MIDCPNIFTY's 120, 140 and 120.
- **What it does not show:** quarterly contracts whose lot was converted while they lived keep a share of odd holdings, so some quarter ends read as a divisor of the true lot (NIFTY's of June 2025 reads 25). MIDCPNIFTY's first two expiries, 26 July and 16 August 2022, have no open interest at all; that of 30 August fits 75.
- FYERS' volumes cannot be used the same way: before August 2026 they are not multiples of the lot.

**Stock F&O lot sizes: read them, do not type them**

- **NSE `fo_mktlots.csv`** at `https://nsearchives.nseindia.com/content/fo/fo_mktlots.csv` gives the lot per symbol per expiry month. Dated copies are kept as `fo_mktlots_DDMMYYYY.csv`.
- **NSE MII contract file** `NSE_FO_contract_ddmmyyyy.csv.gz` is published daily at `https://www.nseindia.com/all-reports-derivatives`. It also carries the tick size (`BidIntrvl`, whole paise) and, as `MaxTradQty`, the freeze quantity plus one per contract (§8), written in exponent form: `6.010000E+02` is 601 (every contract of the 2026-09-01 and 2026-12-14 files, 76,484 and 88,218 rows).
- **Revisions are announced by circular.** [NSE/FAOP/73549](https://www.coimbatorecapital.com/pdf/circular/2095714165Revision-in-Market-Lot-of-Derivative-Contracts-on-Individual-Stocks.pdf) (2026-03-30, read from a broker's copy) took effect 2026-04-29: downward revisions for May 2026 and later expiries, upward for July 2026 and later. NSE/FAOP/76657 (2026-09-30) took effect 2026-10-28; its detail comes from FYERS (unverified: secondary source).
- **On BSE,** the annexure to each notice (e.g. 20260930-58) carries the stock lots.
- **Broker instrument dumps** are a cross-check only.

## 8. Contract facts

**Weekly options**

| value | applies to | effective from | source | checked |
| --- | --- | --- | --- | --- |
| one weekly benchmark per exchange: NIFTY on NSE, SENSEX on BSE | index options | 2024-11-20 | SEBI/HO/MRD/TPD-1/P/CIR/2024/132; [NSE/FAOP/64506](https://nsearchives.nseindia.com/content/circulars/FAOP64506.pdf) | 2026-10-29 |
| last weekly expiries: BANKNIFTY 2024-11-13, MIDCPNIFTY 2024-11-18, FINNIFTY 2024-11-19 | NSE | - | NSE/FAOP/64506 | 2026-10-29 |
| last weekly expiries: SENSEX 50 2024-11-14, BANKEX 2024-11-18 (sasonline.in reverses the two) | BSE | - | [Zerodha bulletin 392870](https://zerodha.com/marketintel/bulletin/392870/discontinuation-of-weekly-derivatives-contracts-from-november-2024) (unverified: secondary source) | 2026-10-29 |

**Expiry days**

| value | applies to | effective from | source | checked |
| --- | --- | --- | --- | --- |
| Thursday weekly; last Thursday monthly | NIFTY | until contracts expiring 2025-08-31 | [NSE/FAOP/68589](https://nsearchives.nseindia.com/content/circulars/FAOP68589.pdf) | 2026-10-29 |
| last Thursday monthly. Previously BANKNIFTY last Wednesday, FINNIFTY last Tuesday, MIDCPNIFTY last Monday, NIFTYNXT50 last Friday | BANKNIFTY (incl. quarterly), FINNIFTY, MIDCPNIFTY, NIFTYNXT50 | existing contracts re-dated 2025-01-01 EOD | [NSE/FAOP/65336](https://nsearchives.nseindia.com/content/circulars/FAOP65336.pdf) | 2026-10-29 |
| Monday (planned for 2025-04-04): **deferred, never implemented** | NSE all | - | NSE/FAOP/66938; [NSE/FAOP/67338](https://nsearchives.nseindia.com/content/circulars/FAOP67338.pdf) | 2026-10-29 |
| Tuesday weekly; last Tuesday for monthly, quarterly, half-yearly and all stock contracts | NSE all index and stock derivatives | contracts expiring on or after 2025-09-01. Existing contracts re-dated 2025-08-28 EOD; long-dated NIFTY and BANKNIFTY re-dated 2025-07-31 EOD | SEBI/HO/MRD/TPD-1/P/CIR/2025/76 (2025-05-26); [NSE/FAOP/68685](https://nsearchives.nseindia.com/content/circulars/FAOP68685.pdf); [NSE/FAOP/68747](https://nsearchives.nseindia.com/content/circulars/FAOP68747.pdf) | 2026-10-29 |
| Friday weekly → Tuesday. Monthly SENSEX last Friday, BANKEX last Monday and SENSEX 50 last Thursday → last Tuesday | BSE index derivatives | 2025-01-01 | BSE 20241128-70, cited in [BSE 20250623-59](https://www.bseindia.com/markets/MarketInfo/DispNewNoticesCirculars.aspx?page=20250623-59); dates per [Economic Times](https://economictimes.indiatimes.com/markets/options/nse-changes-monthly-expiry-days-for-nifty-bank-3-other-fo-contracts-to-thursday/articleshow/115831934.cms) (unverified: secondary source) | 2026-10-29 |
| Thursday weekly (SENSEX); last Thursday monthly (SENSEX, BANKEX, SENSEX 50) | BSE | contracts expiring after 2025-09-01 | BSE 20250623-59 | 2026-10-29 |
| no new SENSEX weekly futures from 2025-07-01; none after 2025-08-12 | BSE | 2025-07-01 | BSE 20250623-59 | 2026-10-29 |
| when the expiry day is a trading holiday, expiry is the **previous trading day** | NSE index and stock derivatives | in force | [NSE contract specifications](https://www.nseindia.com/static/products-services/equity-derivatives-contract-specifications) | 2026-10-29 |
| holiday rule: not found on the BSE pages read | BSE | - | - | 2026-10-29 |

**Tick sizes**

| value | applies to | effective from | source | checked |
| --- | --- | --- | --- | --- |
| ₹0.05, uniform | NSE index options | in force throughout | [NSE/FAOP/67135](https://nsearchives.nseindia.com/content/circulars/FAOP67135.pdf) | 2026-10-29 |
| index ≤ 15,000: ₹0.05; 15,000–30,000: ₹0.10; > 30,000: ₹0.20. Before this, ₹0.05 | NSE index futures | trade date 2025-04-15 | NSE/FAOP/67135 | 2026-10-29 |
| how the futures band is set: from the index close on the month's last trading day, applied to the next month and to all expiries | NSE index futures | 2025-04-15 | NSE/FAOP/67135 | 2026-10-29 |
| same as the underlying's cash-market tick | NSE stock futures | per NSE/FAOP/62175 (2024-05-24) and NSE/FAOP/67134 (2025-03-13) | NSE contract specifications | 2026-10-29 |
| underlying < ₹250: ₹0.01; ≥ ₹250: ₹0.05 (effective date not found) | NSE stock options | not found | NSE contract specifications | 2026-10-29 |
| ₹0.05 | SENSEX and BANKEX futures and options | not found | [BSE contract specification](https://beta.bseindia.com/static/markets/Derivatives/DeriReports/contractindex.aspx). The page shows SENSEX 50 at lot 60, so parts of it are stale | 2026-10-29 |

**Trading hours (IST)**

| value | applies to | effective from | source | checked |
| --- | --- | --- | --- | --- |
| normal market 09:15–15:30 | NSE and BSE F&O | until 2026-07-31 | NSE market timings | 2026-10-29 |
| normal market 09:15–15:40 | F&O, all exchanges | 2026-08-03 | [SEBI HO/47/11/11(3)2025-MRD-POD2/I/2765/2026](https://www.sebi.gov.in/sebi_data/attachdocs/jan-2026/1768576287344.pdf) (2026-01-16) para 4.2.3; [NSE market timings](https://www.nseindia.com/static/market-data/market-timings) | 2026-10-29 |
| index derivatives to 15:45, except expiring index contracts, which stop at 15:30 on expiry day; stock derivatives to 15:45 | F&O | 2026-12-07 | SEBI HO/47/11/11(3)2025-MRD-POD2/I/23843/2026 (2026-10-15), [annexure to NSE/CMTR/76963](https://goyalandassociates.com/static/circulars/NSE_CMTR_76963/Annexure.pdf), read from a broker's copy | 2026-10-29 |
| F&O pre-open, 09:00–09:15: entry to 09:07/09:08 (random close), match 09:08–09:12, buffer to 09:15 | current-month index and stock futures (also next month in the last 5 trading days); not options or spreads | 2025-12-08 | [NSE/FAOP/69898](https://nsearchives.nseindia.com/content/circulars/FAOP69898.pdf), NSE/FAOP/71092, [NSE FAQ](https://nsearchives.nseindia.com/web/mediaattachment/2025-12/FAQs_for_PreOpen_Session_in_Equity_Derivatives_FO_Segment_20251202123640.pdf); [BSE 20251110-40](https://www.bseindia.com/markets/MarketInfo/DispNewNoticesCirculars.aspx?page=20251110-40) | 2026-10-29 |
| pre-open: market and limit orders 09:00–09:05; limit orders only 09:05–09:10, random close in the last 2 minutes; match 09:10–09:12; buffer to 09:15 | cash pre-open and F&O futures pre-open | 2026-09-07 | SEBI 2026-01-16 para 6.2; [NSE cash pre-open](https://www.nseindia.com/static/products-services/equity-market-pre-open); [NSE F&O pre-open](https://www.nseindia.com/static/products-services/equity-derivatives-pre-open-session) (updated 2026-09-04); NSE/CMTR/74969 per Dhan (unverified: secondary source) | 2026-10-29 |
| cash: pre-open 09:00–09:08 entry; normal 09:15–15:30; closing session 15:40–16:00 | NSE cash | until 2026-07-31 | NSE market timings (equities section) | 2026-10-29 |
| for F&O stocks: CTS 09:15–15:15. CAS 15:15–15:35 (reference price 15:15–15:20, entry 15:20–15:30 with random close 15:28–15:30, matching to 15:35). Post-close 15:50–16:00. Other securities: CTS to 15:30 | NSE cash | 2026-08-03 | SEBI 2026-01-16; [NSE CAS page](https://www.nseindia.com/static/products-services/closing-auction-session); [NSE press release 2026-08-03](https://nsearchives.nseindia.com/web/pressrelease/2026-08/PR_cc_03082026_20260803232411.pdf) | 2026-10-29 |
| CAS moves to 15:30–15:40 | cash | 2026-12-07 | SEBI 2026-10-15 | 2026-10-29 |

**Settlement price at expiry**

- **Index contracts** settle on the closing value of the index; **stock contracts** on the CC's volume-weighted closing price across exchanges.
- **Until 2026-07-31,** closing prices were the VWAP of the last 30 minutes of CTS.
- **From 2026-08-03,** the closing prices of F&O stocks come from CAS (SEBI 2026-01-16, paras 1 and 4.9).
- **From 2026-12-07,** expiry settlement uses the VWAP of the constituents over the last 30 minutes of CTS (SEBI 2026-10-15, para 4.9).

**Quantity freeze limits (maximum quantity per order; NSE revises them monthly)**

| value | applies to | effective from | source | checked |
| --- | --- | --- | --- | --- |
| NIFTY 1,800; BANKNIFTY 600; FINNIFTY 1,200; MIDCPNIFTY 2,800; NIFTYNXT50 600 | NSE | 2026-03-02 | [NSE/FAOP/73039](https://nsearchives.nseindia.com/content/circulars/FAOP73039.pdf) | 2026-10-29 |
| NIFTY 1,800; BANKNIFTY 900; FINNIFTY 1,800; MIDCPNIFTY 2,800; NIFTYNXT50 600 | NSE | 2026-06-01 | [NSE/FAOP/74469](https://nsearchives.nseindia.com/content/circulars/FAOP74469.pdf) | 2026-10-29 |
| NIFTY 1,800; BANKNIFTY 600; FINNIFTY 1,800; MIDCPNIFTY 2,800; NIFTYNXT50 600 | NSE | 2026-07-01 | [Zerodha bulletin 451659](https://zerodha.com/marketintel/bulletin/451659/quantity-freeze-limits-for-indices-from-july-01-2026) (unverified: secondary source) | 2026-10-29 |
| not found | NSE, August 2026 | not found | - | 2026-10-29 |
| NIFTY 1,800; BANKNIFTY 600; FINNIFTY 1,800; MIDCPNIFTY 2,800; NIFTYNXT50 600 | NSE | 2026-09-01 | [Hindu BusinessLine](https://www.thehindubusinessline.com/markets/nse-revises-quantity-freeze-limits-for-index-fo-contracts-from-sep-1/article71414570.ece) (unverified: secondary source) | 2026-10-29 |
| NIFTY 3,510; BANKNIFTY 1,440; FINNIFTY 3,240; MIDCPNIFTY 5,760; NIFTYNXT50 1,125. Fixed: the monthly formula no longer applies | NSE | 2026-10-05 | [NSE/FAOP/76693](https://nsearchives.nseindia.com/content/circulars/FAOP76693.pdf) | 2026-10-29 |
| NIFTY 1,800; BANKNIFTY 900; FINNIFTY 1,800; MIDCPNIFTY 2,800; NIFTYNXT50 600 | NSE | 2026-11-02 | [NSE/FAOP/77189](https://nsearchives.nseindia.com/content/circulars/FAOP77189.pdf), circular 149/2026 | 2026-12-15 |
| NIFTY 1,800; BANKNIFTY 600; FINNIFTY 1,200; MIDCPNIFTY 2,800; NIFTYNXT50 600 | NSE | 2026-12-01 | [NSE/FAOP/77683](https://nsearchives.nseindia.com/content/circulars/FAOP77683.pdf), circular 168/2026 | 2026-12-15 |
| SENSEX options 1,000 | BSE | 2023-06-22 | [BSE 20230621-48](https://www.bseindia.com/markets/MarketInfo/DispNewNoticesCirculars.aspx?page=20230621-48); still current per [PhonePe](https://www.phonepeinvest.com/support/home/trading-investment/futures-and-options/getting-started/what-is-the-freeze-quantity-for-index-fo-on-bse-and-nse/) (unverified: secondary source) | 2026-10-29 |
| BANKEX 900 | BSE | not found | PhonePe (unverified: secondary source) | 2026-10-29 |

An order above its freeze quantity is split by the broker into orders of at most that quantity, and each pays brokerage. The cash market has no freeze quantity, so an equity order is one order (SIM-30). **An order is frozen when its quantity is more than the freeze quantity** ("all orders entered in the trading system having quantity more than the respective freeze quantity limit", NSE circular 53/2021, [NSE/FAOP/49118](https://archives.nseindia.com/content/circulars/FAOP49118.pdf), 2021-07-31), so the freeze quantity is the largest order. NSE's contract file `NSE_FO_contract_ddmmyyyy.csv.gz`, which each freeze circular asks members to load, gives each contract a `MaxTradQty` one above it: on 2026-12-14 NIFTY 1,801, BANKNIFTY 601, FINNIFTY 1,201 and MIDCPNIFTY 2,801 against 168/2026's 1,800, 600, 1,200 and 2,800. StrategySpace keeps these limits in the admin table `freeze_quantities` (SIM-29), by underlying, kind and date, none seeded: the lot import enters `MaxTradQty − 1` from each stored day's contract file where it changes (SIM-30), the admin may enter a row by hand, which the import never changes, and a run charges brokerage per slice where one is in force and marks its brokerage a floor where none is ([simulator](../../engine/next/simulator.md) §6).

## 9. Worked example (rates in force on 2026-10-29, NSE)

**Assumptions**

- NIFTY lot 65.
- Each leg is one executed order, priced at Zerodha's or Dhan's brokerage (identical for these trades).
- GST at 18% on brokerage + transaction charge + SEBI fee + IPFT.
- Values are unrounded. Contract notes round each line to the paisa, and whether a broker rounds per trade or per day was not found.

**A. Sell 1 lot of a NIFTY weekly option at ₹100, buy it back at ₹80**

Sell premium ₹6,500, buy premium ₹5,200, premium turnover ₹11,700.

| item | basis | ₹ |
| --- | --- | --- |
| brokerage | 2 orders × ₹20 | 40.0000 |
| STT | 0.15% × 6,500 (sell leg) | 9.7500 |
| NSE transaction charge | ₹3,552.99/cr × 11,700 | 4.1570 |
| NSE IPFT | ₹0.01/cr × 11,700 | 0.0000117 |
| SEBI fee | ₹10/cr × 11,700 | 0.0117 |
| stamp duty | 0.003% × 5,200 (buy leg) | 0.1560 |
| GST | 18% × 44.1687 | 7.9504 |
| **total charges** | | **62.0251** |

Gross P&L is (100 − 80) × 65 = ₹1,300.00, so net P&L is **₹1,237.97**.

**B. NIFTY futures, buy 1 lot and sell 1 lot, both at ₹25,000**

Each side is ₹16,25,000, so turnover is ₹32,50,000.

| item | basis | ₹ |
| --- | --- | --- |
| brokerage | 2 × min(₹20, 0.03% × 16,25,000 = ₹487.50) | 40.0000 |
| STT | 0.05% × 16,25,000 (sell leg) | 812.5000 |
| NSE transaction charge | ₹182.99/cr × 32,50,000 | 59.4718 |
| NSE IPFT | ₹0.01/cr × 32,50,000 | 0.0033 |
| SEBI fee | ₹10/cr × 32,50,000 | 3.2500 |
| stamp duty | 0.002% × 16,25,000 (buy leg) | 32.5000 |
| GST | 18% × 102.7250 | 18.4905 |
| **total charges** | | **966.2155** |

**A check across the 2026-04-01 STT change.** The same trades on 2026-03-15 (lot 65, NSE split already 306.99 / 182.99) differ only in STT. Example A then has STT ₹6.50 and a total of ₹58.7751. Example B has STT ₹325.00 and a total of ₹478.7155.

## Values not verified from an official source

- **GST scope:** which components carry the 18% (secondary only); the rate itself is official.
- **Stamp duty on options:** that premium is the base.
- **A stock option's or a stock future's delivery at expiry:** STT 0.1% on each side and stamp duty 0.015% on the purchaser rest on press reports and a broker's FAQ, not on NSE's circular; whether the exercise STT is also charged on top is not known (§1).
- **SENSEX 20 → 25:** that BSE notice 20260930-58's upward index is SENSEX and that the new lot is 25.
- **BANKEX:** the current lot of 30, and the freeze limits for SENSEX (current status) and BANKEX.
- **BSE expiry dates for 2025-01-01:** the Friday/Monday/Thursday to Tuesday move rests on the press, though the notice number is official.
- **BSE last weekly expiries:** SENSEX 50 and BANKEX.
- **NSE freeze limits:** for July and September 2026; August 2026 was not found.
- **NSE/FAOP/76657:** its stock lot details.
- **Pre-open circular:** the number NSE/CMTR/74969.
- **BSE clearing charge:** ₹0.02 per trade.
- **The first 20-lot SENSEX weekly:** 2025-01-07.
- **Texts read from broker-hosted copies:** NSE/FAOP/73549 and the SEBI circular of 2026-10-15. Their wording is official, but neither came from the issuer's own host.
- **Not found at all:** the STT origin dates for the equity rates, the effective date of the stock-option tick rule, the BSE holiday rule, a BSE IPF levy to clients, and the brokerage effective dates.

## Sources

All read on 2026-10-29.

1. Finance Act 2026 (No. 4 of 2026), Gazette: https://egazette.gov.in/WriteReadData/2026/271439.pdf
2. NSE/FATAX/73524 (2026-03-31), STT from 2026-04-01: https://nsearchives.nseindia.com/content/circulars/FATAX73524.pdf
3. NSE/FATAX/63809 (2024-09-09), STT from 2024-10-01: https://nsearchives.nseindia.com/content/circulars/FATAX63809.pdf
4. BSE notice 20260331-7, STT: https://www.bseindia.com/downloads/UploadDocs/Notices/20260331-7/20260331-7.pdf
5. NSE STT page: https://www.nseindia.com/static/products-services/equity-derivatives-securities-transaction-tax
6. NSE/FA/73061 (2026-02-27), transaction charges and IPFT: https://nsearchives.nseindia.com/content/circulars/FA73061.pdf
7. NSE/FA/56129 (2023-03-24), slabs and IPFT from 2023-04-01: https://archives.nseindia.com/content/circulars/FA56129.pdf
8. NSE/FA/64232 or 64323 (2024-09-27), summary: https://teamleaseregtech.com/updates/article/35552/nse-issued-the-revised-in-transaction-charges
9. SEBI True to Label circular (2024-07-01): https://www.sebi.gov.in/legal/circulars/jul-2024/charges-levied-by-market-infrastructure-institutions-true-to-label_84506.html
10. BSE 20240927-37, derivatives charges: https://www.bseindia.com/markets/MarketInfo/DispNewNoticesCirculars.aspx?page=20240927-37
11. BSE derivatives fees page: https://www.bseindia.com/static/members/TFDerivative.aspx
12. BSE 20221109-7 and the equity fees page: https://www.bseindia.com/markets/MarketInfo/DispNewNoticesCirculars.aspx?page=20221109-7, https://www.bseindia.com/static/members/tfequity
13. SEBI (Payment of Fees) (Amendment) Regulations 2019: https://taxguru.in/sebi/sebi-payment-of-fees-amendment-regulations-2019.html
14. NSE levies page (SEBI fee, stamp duty): https://www.nseindia.com/static/invest/first-time-investor-sebi-turnover-fees-stt-other-levies
15. NSE stamp duty page: https://www.nseindia.com/static/invest/first-time-investor-stamp-duty-charges-taxes
16. SEBI stamp duty FAQ: https://www.sebi.gov.in/sebi_data/faqfiles/dec-2021/1639980911330.pdf
17. GST Council, 56th meeting: https://gstcouncil.gov.in/sites/default/files/2025-09/press_release_press_information_bureau_0.pdf
18. Zerodha charges: https://zerodha.com/charges/
19. Dhan pricing: https://dhan.co/pricing/
20. NSE/FAOP/64625, 67372, 70616, 61415 (index lot sizes): https://nsearchives.nseindia.com/content/circulars/FAOP64625.pdf, https://nsearchives.nseindia.com/content/circulars/FAOP67372.pdf, https://nsearchives.nseindia.com/content/circulars/FAOP70616.pdf, https://nsearchives.nseindia.com/content/circulars/FAOP61415.pdf
21. NSE lot files: https://nsearchives.nseindia.com/content/fo/fo_mktlots.csv, https://nsearchives.nseindia.com/content/fo/fo_mktlots_30032026.csv
22. BSE lot notices 20241021-13, 20250401-8, 20260930-58: https://www.bseindia.com/markets/MarketInfo/DispNewNoticesCirculars.aspx?page=20241021-13, https://www.bseindia.com/markets/MarketInfo/DispNewNoticesCirculars.aspx?page=20250401-8, https://www.bseindia.com/downloads/UploadDocs/Notices/20260930-58/20260930-58.pdf
23. Zerodha bulletins 460276, 392870, 451659; FYERS notice; ICICI Direct FAQ; Zerodha support (lot sizes); PhonePe (freeze limits): links in the rows above
24. NSE/FAOP/64506, 65336, 67338, 68589, 68685, 68747 (expiries): https://nsearchives.nseindia.com/content/circulars/FAOP64506.pdf, https://nsearchives.nseindia.com/content/circulars/FAOP65336.pdf, https://nsearchives.nseindia.com/content/circulars/FAOP67338.pdf, https://nsearchives.nseindia.com/content/circulars/FAOP68589.pdf, https://nsearchives.nseindia.com/content/circulars/FAOP68685.pdf, https://nsearchives.nseindia.com/content/circulars/FAOP68747.pdf
25. BSE 20250623-59 (expiry to Thursday): https://www.bseindia.com/markets/MarketInfo/DispNewNoticesCirculars.aspx?page=20250623-59
26. NSE contract specifications and NSE/FAOP/67135 (ticks): https://www.nseindia.com/static/products-services/equity-derivatives-contract-specifications, https://nsearchives.nseindia.com/content/circulars/FAOP67135.pdf
27. BSE contract specification: https://beta.bseindia.com/static/markets/Derivatives/DeriReports/contractindex.aspx
28. NSE market timings: https://www.nseindia.com/static/market-data/market-timings
29. F&O pre-open: https://nsearchives.nseindia.com/content/circulars/FAOP69898.pdf, https://www.nseindia.com/static/products-services/equity-derivatives-pre-open-session, https://www.bseindia.com/markets/MarketInfo/DispNewNoticesCirculars.aspx?page=20251110-40
30. SEBI CAS circular (2026-01-16): https://www.sebi.gov.in/sebi_data/attachdocs/jan-2026/1768576287344.pdf; NSE CAS page: https://www.nseindia.com/static/products-services/closing-auction-session; NSE press release 2026-08-03: https://nsearchives.nseindia.com/web/pressrelease/2026-08/PR_cc_03082026_20260803232411.pdf
31. SEBI circular (2026-10-15), CAS review: https://goyalandassociates.com/static/circulars/NSE_CMTR_76963/Annexure.pdf
32. NSE freeze circulars 73039, 74469, 76693, 77189, 77683 and the pre-trade risk controls circular 49118: https://nsearchives.nseindia.com/content/circulars/FAOP73039.pdf, https://nsearchives.nseindia.com/content/circulars/FAOP74469.pdf, https://nsearchives.nseindia.com/content/circulars/FAOP76693.pdf, https://nsearchives.nseindia.com/content/circulars/FAOP77189.pdf, https://nsearchives.nseindia.com/content/circulars/FAOP77683.pdf, https://archives.nseindia.com/content/circulars/FAOP49118.pdf; BSE 20230621-48: https://www.bseindia.com/markets/MarketInfo/DispNewNoticesCirculars.aspx?page=20230621-48

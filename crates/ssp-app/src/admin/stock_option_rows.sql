insert into charge_rates (exchange, instrument_kind, component, side, basis, rate_ppb, applies_to, effective_from, source, note)
select exchange, 'stock_option', component, side, basis, rate_ppb, applies_to, effective_from::date, source, note
from (values
    ('stt', 'sell', 'premium_turnover', 1000000, null::text[], '2024-10-01', 'Finance (No. 2) Act 2024; NSE/FATAX/63809', 'indian-market-costs-and-contracts.md §1: the sale of an option, index or stock'),
    ('stt', 'sell', 'premium_turnover', 1500000, null, '2026-04-01', 'Finance Act 2026 s.159; NSE/FATAX/73524; BSE 20260331-7', 'indian-market-costs-and-contracts.md §1: the sale of an option, index or stock'),
    ('stt', 'both', 'settlement_value', 1000000, null, '2018-07-01', 'Business Standard 2018-08-28 (the CBDT to the Bombay High Court) and 2018-08-29 (the court upholds NSE''s levy); PhillipCapital''s FAQ on physically settled equity derivatives (unverified: secondary sources)', 'indian-market-costs-and-contracts.md §1: a stock option in the money at expiry is a delivery of shares; each side pays the equity delivery rate on settlement price × quantity, and no exercise STT on intrinsic value'),
    ('sebi_fee', 'both', 'premium_turnover', 1000, null, '2019-04-01', 'SEBI (Payment of Fees) (Amendment) Regulations 2019, SEBI/L.A.D.-N.R.O./G.N./2019/03', 'indian-market-costs-and-contracts.md §3: on premium; whether the exercised notional is billed was not found'),
    ('stamp_duty', 'buy', 'premium_turnover', 30000, null, '2020-07-01', 'Indian Stamp Act 1899 as amended by the Finance Act 2019; NSE stamp duty page; premium as the base per Zerodha (unverified: secondary source)', 'indian-market-costs-and-contracts.md §4: equity options'),
    ('stamp_duty', 'buy', 'settlement_value', 150000, null, '2020-07-01', 'Indian Stamp Act 1899 as amended by the Finance Act 2019; NSE stamp duty page (equity delivery); PhillipCapital''s FAQ on physically settled equity derivatives (unverified: secondary source)', 'indian-market-costs-and-contracts.md §4: the purchaser of the shares delivered on a stock option, as equity delivery'),
    ('gst', 'both', 'charges', 180000000, '{brokerage,exchange_txn,sebi_fee,ipft,clearing}', '2024-10-01', 'GST Council, 56th meeting (2025-09-22); the base per Zerodha and Dhan (unverified: secondary source)', 'indian-market-costs-and-contracts.md §5: none on STT or stamp duty')
) as rates (component, side, basis, rate_ppb, applies_to, effective_from, source, note)
cross join (values ('NSE'), ('BSE')) as exchanges (exchange);

insert into charge_rates (exchange, instrument_kind, component, side, basis, rate_ppb, effective_from, source, note) values
    ('NSE', 'stock_option', 'exchange_txn', 'both', 'premium_turnover', 350300, '2024-10-01', 'NSE/FA/64323; NSE/FA/73061 (existing)', 'indian-market-costs-and-contracts.md §2: equity options, index and stock, ₹3,503/cr of premium'),
    ('NSE', 'stock_option', 'ipft', 'both', 'premium_turnover', 5000, '2024-10-01', 'NSE/FA/56129; NSE/FA/73061 (existing)', 'indian-market-costs-and-contracts.md §3: ₹50/cr from 2023-04-01'),
    ('NSE', 'stock_option', 'exchange_txn', 'both', 'premium_turnover', 355299, '2026-03-01', 'NSE/FA/73061', 'indian-market-costs-and-contracts.md §2: equity options, index and stock, ₹3,552.99/cr of premium'),
    ('NSE', 'stock_option', 'ipft', 'both', 'premium_turnover', 1, '2026-03-01', 'NSE/FA/73061', 'indian-market-costs-and-contracts.md §3: ₹0.01/cr'),
    ('BSE', 'stock_option', 'exchange_txn', 'both', 'premium_turnover', 50000, '2024-10-01', 'BSE 20240927-37', 'indian-market-costs-and-contracts.md §2: stock options, ₹500/cr of premium, continued unchanged on 2024-10-01');

alter table lot_sizes drop constraint lot_sizes_instrument_kind_check;
alter table lot_sizes add constraint lot_sizes_instrument_kind_check
    check (instrument_kind in ('index_option', 'index_future', 'stock_future', 'stock_option', 'equity'));

alter table lot_days drop constraint lot_days_instrument_kind_check;
alter table lot_days add constraint lot_days_instrument_kind_check
    check (instrument_kind in ('index_option', 'index_future', 'stock_future', 'stock_option', 'equity'));

alter table charge_rates drop constraint charge_rates_instrument_kind_check;
alter table charge_rates add constraint charge_rates_instrument_kind_check
    check (instrument_kind in (
        'index_option', 'index_future', 'stock_future', 'stock_option', 'equity_intraday', 'equity_delivery'
    ));

insert into charge_rates (exchange, instrument_kind, component, side, basis, rate_ppb, applies_to, effective_from, source, note)
select exchange, 'stock_option', component, side, basis, rate_ppb, applies_to, effective_from::date, source, note
from (values
    ('stt', 'sell', 'premium_turnover', 1000000, null::text[], '2024-10-01', 'Finance (No. 2) Act 2024; NSE/FATAX/63809', 'indian-market-costs-and-contracts.md §1: the sale of an option, index or stock'),
    ('stt', 'sell', 'premium_turnover', 1500000, null, '2026-04-01', 'Finance Act 2026 s.159; NSE/FATAX/73524; BSE 20260331-7', 'indian-market-costs-and-contracts.md §1: the sale of an option, index or stock'),
    ('stt_on_exercise', 'buy', 'settlement_value', 1250000, null, '2024-10-01', 'NSE/FATAX/63809; NSE/FATAX/73524', 'indian-market-costs-and-contracts.md §1: as an index option''s; the base is ambiguous, the intrinsic value in NSE''s definition or the settlement price in its procedure note'),
    ('stt_on_exercise', 'buy', 'settlement_value', 1500000, null, '2026-04-01', 'Finance Act 2026 s.159; NSE/FATAX/73524', 'indian-market-costs-and-contracts.md §1: as an index option''s; the base is ambiguous, the intrinsic value in NSE''s definition or the settlement price in its procedure note'),
    ('sebi_fee', 'both', 'premium_turnover', 1000, null, '2019-04-01', 'SEBI (Payment of Fees) (Amendment) Regulations 2019, SEBI/L.A.D.-N.R.O./G.N./2019/03', 'indian-market-costs-and-contracts.md §3: on premium; whether the exercised notional is billed was not found'),
    ('stamp_duty', 'buy', 'premium_turnover', 30000, null, '2020-07-01', 'Indian Stamp Act 1899 as amended by the Finance Act 2019; NSE stamp duty page; premium as the base per Zerodha (unverified: secondary source)', 'indian-market-costs-and-contracts.md §4: equity options'),
    ('gst', 'both', 'charges', 180000000, '{brokerage,exchange_txn,sebi_fee,ipft,clearing}', '2024-10-01', 'GST Council, 56th meeting (2025-09-22); the base per Zerodha and Dhan (unverified: secondary source)', 'indian-market-costs-and-contracts.md §5: none on STT or stamp duty')
) as rates (component, side, basis, rate_ppb, applies_to, effective_from, source, note)
cross join (values ('NSE'), ('BSE')) as exchanges (exchange);

insert into charge_rates (exchange, instrument_kind, component, side, basis, rate_ppb, effective_from, source, note) values
    ('NSE', 'stock_option', 'exchange_txn', 'both', 'premium_turnover', 350300, '2024-10-01', 'NSE/FA/64323; NSE/FA/73061 (existing)', 'indian-market-costs-and-contracts.md §2: equity options, index and stock, ₹3,503/cr of premium'),
    ('NSE', 'stock_option', 'ipft', 'both', 'premium_turnover', 5000, '2024-10-01', 'NSE/FA/56129; NSE/FA/73061 (existing)', 'indian-market-costs-and-contracts.md §3: ₹50/cr from 2023-04-01'),
    ('NSE', 'stock_option', 'exchange_txn', 'both', 'premium_turnover', 355299, '2026-03-01', 'NSE/FA/73061', 'indian-market-costs-and-contracts.md §2: equity options, index and stock, ₹3,552.99/cr of premium'),
    ('NSE', 'stock_option', 'ipft', 'both', 'premium_turnover', 1, '2026-03-01', 'NSE/FA/73061', 'indian-market-costs-and-contracts.md §3: ₹0.01/cr'),
    ('BSE', 'stock_option', 'exchange_txn', 'both', 'premium_turnover', 50000, '2024-10-01', 'BSE 20240927-37', 'indian-market-costs-and-contracts.md §2: stock options, ₹500/cr of premium, continued unchanged on 2024-10-01');

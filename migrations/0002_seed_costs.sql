insert into market_sessions (exchange, segment, open, close, expiring_index_close, effective_from, source, note) values
    ('NSE', 'fo', '09:15', '15:30', null, '2024-10-01', 'NSE market timings', 'indian-market-costs-and-contracts.md §8'),
    ('NSE', 'fo', '09:15', '15:40', null, '2026-08-03', 'SEBI HO/47/11/11(3)2025-MRD-POD2/I/2765/2026 (2026-01-16) para 4.2.3; NSE market timings', 'indian-market-costs-and-contracts.md §8: the closing auction session'),
    ('NSE', 'fo', '09:15', '15:45', '15:30', '2026-12-07', 'SEBI HO/47/11/11(3)2025-MRD-POD2/I/23843/2026 (2026-10-15); annexure to NSE/CMTR/76963', 'indian-market-costs-and-contracts.md §8: expiring index contracts stop at 15:30 on expiry day'),
    ('BSE', 'fo', '09:15', '15:30', null, '2024-10-01', 'NSE market timings', 'indian-market-costs-and-contracts.md §8'),
    ('BSE', 'fo', '09:15', '15:40', null, '2026-08-03', 'SEBI HO/47/11/11(3)2025-MRD-POD2/I/2765/2026 (2026-01-16) para 4.2.3', 'indian-market-costs-and-contracts.md §8: F&O on all exchanges'),
    ('BSE', 'fo', '09:15', '15:45', '15:30', '2026-12-07', 'SEBI HO/47/11/11(3)2025-MRD-POD2/I/23843/2026 (2026-10-15)', 'indian-market-costs-and-contracts.md §8: expiring index contracts stop at 15:30 on expiry day'),
    ('NSE', 'cm', '09:15', '15:30', null, '2024-10-01', 'NSE market timings, equities', 'indian-market-costs-and-contracts.md §8'),
    ('NSE', 'cm', '09:15', '15:15', null, '2026-08-03', 'SEBI HO/47/11/11(3)2025-MRD-POD2/I/2765/2026 (2026-01-16); NSE closing auction session page; NSE press release 2026-08-03', 'indian-market-costs-and-contracts.md §8: continuous trading of F&O stocks; other securities trade to 15:30'),
    ('NSE', 'cm', '09:15', '15:30', null, '2026-12-07', 'SEBI HO/47/11/11(3)2025-MRD-POD2/I/23843/2026 (2026-10-15)', 'indian-market-costs-and-contracts.md §8: the closing auction moves to 15:30-15:40');

insert into lot_sizes (underlying, instrument_kind, lot_size, first_expiry, source, note)
select underlying, kind, lot_size, first_expiry::date, source, note
from (values
    ('NIFTY', 75, '2025-01-02', 'NSE/FAOP/64625', 'indian-market-costs-and-contracts.md §7'),
    ('NIFTY', 65, '2026-01-06', 'NSE/FAOP/70616', 'indian-market-costs-and-contracts.md §7'),
    ('BANKNIFTY', 35, '2025-07-31', 'NSE/FAOP/67372', 'indian-market-costs-and-contracts.md §7'),
    ('BANKNIFTY', 30, '2026-01-27', 'NSE/FAOP/70616', 'indian-market-costs-and-contracts.md §7'),
    ('FINNIFTY', 65, '2025-02-27', 'NSE/FAOP/64625; NSE/FAOP/65336', 'indian-market-costs-and-contracts.md §7'),
    ('FINNIFTY', 60, '2026-01-27', 'NSE/FAOP/70616', 'indian-market-costs-and-contracts.md §7'),
    ('MIDCPNIFTY', 140, '2025-07-31', 'NSE/FAOP/67372', 'indian-market-costs-and-contracts.md §7'),
    ('MIDCPNIFTY', 120, '2026-01-27', 'NSE/FAOP/70616', 'indian-market-costs-and-contracts.md §7'),
    ('SENSEX', 20, '2025-01-07', 'BSE 20241021-13; ICICI Direct FAQ (unverified: secondary source)', 'indian-market-costs-and-contracts.md §7: the first 20-lot weekly'),
    ('SENSEX', 25, '2027-01-01', 'BSE 20260930-58; Zerodha and FYERS notices (unverified: secondary source)', 'indian-market-costs-and-contracts.md §7: January 2027 and later expiries'),
    ('BANKEX', 30, '2025-02-01', 'BSE 20241021-13; BSE 20250401-8; Zerodha support (unverified: secondary source)', 'indian-market-costs-and-contracts.md §7')
) as lots (underlying, lot_size, first_expiry, source, note)
cross join (values ('index_option'), ('index_future')) as kinds (kind);

insert into charge_rates (exchange, instrument_kind, component, side, basis, rate_ppb, applies_to, effective_from, source, note)
select exchange, kind, component, side, basis, rate_ppb, applies_to, effective_from::date, source, note
from (values
    ('index_option', 'stt', 'sell', 'premium_turnover', 1000000, null::text[], '2024-10-01', 'Finance (No. 2) Act 2024; NSE/FATAX/63809', 'indian-market-costs-and-contracts.md §1'),
    ('index_option', 'stt', 'sell', 'premium_turnover', 1500000, null, '2026-04-01', 'Finance Act 2026 s.159; NSE/FATAX/73524; BSE 20260331-7', 'indian-market-costs-and-contracts.md §1'),
    ('index_future', 'stt', 'sell', 'turnover', 200000, null, '2024-10-01', 'Finance (No. 2) Act 2024; NSE/FATAX/63809', 'indian-market-costs-and-contracts.md §1'),
    ('index_future', 'stt', 'sell', 'turnover', 500000, null, '2026-04-01', 'Finance Act 2026 s.159; NSE/FATAX/73524; BSE 20260331-7', 'indian-market-costs-and-contracts.md §1'),
    ('stock_future', 'stt', 'sell', 'turnover', 200000, null, '2024-10-01', 'Finance (No. 2) Act 2024; NSE/FATAX/63809', 'indian-market-costs-and-contracts.md §1'),
    ('stock_future', 'stt', 'sell', 'turnover', 500000, null, '2026-04-01', 'Finance Act 2026 s.159; NSE/FATAX/73524; BSE 20260331-7', 'indian-market-costs-and-contracts.md §1'),
    ('equity_intraday', 'stt', 'sell', 'turnover', 250000, null, '2024-10-01', 'NSE/FATAX/63809; NSE/FATAX/73524 (no change)', 'indian-market-costs-and-contracts.md §1: origin date not checked'),
    ('equity_delivery', 'stt', 'both', 'turnover', 1000000, null, '2024-10-01', 'NSE/FATAX/63809; NSE/FATAX/73524 (no change)', 'indian-market-costs-and-contracts.md §1: origin date not checked'),
    ('index_option', 'stt_on_exercise', 'buy', 'settlement_value', 1250000, null, '2024-10-01', 'NSE/FATAX/63809; NSE/FATAX/73524', 'indian-market-costs-and-contracts.md §1: the base is ambiguous, the intrinsic value in NSE''s definition or the settlement price in its procedure note'),
    ('index_option', 'stt_on_exercise', 'buy', 'settlement_value', 1500000, null, '2026-04-01', 'Finance Act 2026 s.159; NSE/FATAX/73524', 'indian-market-costs-and-contracts.md §1: the base is ambiguous, the intrinsic value in NSE''s definition or the settlement price in its procedure note'),
    ('index_option', 'sebi_fee', 'both', 'premium_turnover', 1000, null, '2019-04-01', 'SEBI (Payment of Fees) (Amendment) Regulations 2019, SEBI/L.A.D.-N.R.O./G.N./2019/03', 'indian-market-costs-and-contracts.md §3: on premium; whether the exercised notional is billed was not found'),
    ('index_future', 'sebi_fee', 'both', 'turnover', 1000, null, '2019-04-01', 'SEBI (Payment of Fees) (Amendment) Regulations 2019, SEBI/L.A.D.-N.R.O./G.N./2019/03', 'indian-market-costs-and-contracts.md §3'),
    ('stock_future', 'sebi_fee', 'both', 'turnover', 1000, null, '2019-04-01', 'SEBI (Payment of Fees) (Amendment) Regulations 2019, SEBI/L.A.D.-N.R.O./G.N./2019/03', 'indian-market-costs-and-contracts.md §3'),
    ('equity_intraday', 'sebi_fee', 'both', 'turnover', 1000, null, '2019-04-01', 'SEBI (Payment of Fees) (Amendment) Regulations 2019, SEBI/L.A.D.-N.R.O./G.N./2019/03', 'indian-market-costs-and-contracts.md §3'),
    ('equity_delivery', 'sebi_fee', 'both', 'turnover', 1000, null, '2019-04-01', 'SEBI (Payment of Fees) (Amendment) Regulations 2019, SEBI/L.A.D.-N.R.O./G.N./2019/03', 'indian-market-costs-and-contracts.md §3'),
    ('index_option', 'stamp_duty', 'buy', 'premium_turnover', 30000, null, '2020-07-01', 'Indian Stamp Act 1899 as amended by the Finance Act 2019; NSE stamp duty page; premium as the base per Zerodha (unverified: secondary source)', 'indian-market-costs-and-contracts.md §4'),
    ('index_future', 'stamp_duty', 'buy', 'turnover', 20000, null, '2020-07-01', 'Indian Stamp Act 1899 as amended by the Finance Act 2019; NSE stamp duty page', 'indian-market-costs-and-contracts.md §4'),
    ('stock_future', 'stamp_duty', 'buy', 'turnover', 20000, null, '2020-07-01', 'Indian Stamp Act 1899 as amended by the Finance Act 2019; NSE stamp duty page', 'indian-market-costs-and-contracts.md §4'),
    ('equity_intraday', 'stamp_duty', 'buy', 'turnover', 30000, null, '2020-07-01', 'Indian Stamp Act 1899 as amended by the Finance Act 2019; NSE stamp duty page', 'indian-market-costs-and-contracts.md §4'),
    ('equity_delivery', 'stamp_duty', 'buy', 'turnover', 150000, null, '2020-07-01', 'Indian Stamp Act 1899 as amended by the Finance Act 2019; NSE stamp duty page', 'indian-market-costs-and-contracts.md §4'),
    ('index_option', 'gst', 'both', 'charges', 180000000, '{brokerage,exchange_txn,sebi_fee,ipft,clearing}', '2024-10-01', 'GST Council, 56th meeting (2025-09-22); the base per Zerodha and Dhan (unverified: secondary source)', 'indian-market-costs-and-contracts.md §5: none on STT or stamp duty'),
    ('index_future', 'gst', 'both', 'charges', 180000000, '{brokerage,exchange_txn,sebi_fee,ipft,clearing}', '2024-10-01', 'GST Council, 56th meeting (2025-09-22); the base per Zerodha and Dhan (unverified: secondary source)', 'indian-market-costs-and-contracts.md §5: none on STT or stamp duty'),
    ('stock_future', 'gst', 'both', 'charges', 180000000, '{brokerage,exchange_txn,sebi_fee,ipft,clearing}', '2024-10-01', 'GST Council, 56th meeting (2025-09-22); the base per Zerodha and Dhan (unverified: secondary source)', 'indian-market-costs-and-contracts.md §5: none on STT or stamp duty'),
    ('equity_intraday', 'gst', 'both', 'charges', 180000000, '{brokerage,exchange_txn,sebi_fee,ipft,clearing}', '2024-10-01', 'GST Council, 56th meeting (2025-09-22); the base per Zerodha and Dhan (unverified: secondary source)', 'indian-market-costs-and-contracts.md §5: none on STT or stamp duty'),
    ('equity_delivery', 'gst', 'both', 'charges', 180000000, '{brokerage,exchange_txn,sebi_fee,ipft,clearing}', '2024-10-01', 'GST Council, 56th meeting (2025-09-22); the base per Zerodha and Dhan (unverified: secondary source)', 'indian-market-costs-and-contracts.md §5: none on STT or stamp duty')
) as rates (kind, component, side, basis, rate_ppb, applies_to, effective_from, source, note)
cross join (values ('NSE'), ('BSE')) as exchanges (exchange);

insert into charge_rates (exchange, instrument_kind, component, side, basis, rate_ppb, effective_from, source, note) values
    ('NSE', 'index_option', 'exchange_txn', 'both', 'premium_turnover', 350300, '2024-10-01', 'NSE/FA/64323; NSE/FA/73061 (existing)', 'indian-market-costs-and-contracts.md §2: ₹3,503/cr of premium'),
    ('NSE', 'index_option', 'ipft', 'both', 'premium_turnover', 5000, '2024-10-01', 'NSE/FA/56129; NSE/FA/73061 (existing)', 'indian-market-costs-and-contracts.md §3: ₹50/cr from 2023-04-01'),
    ('NSE', 'index_option', 'exchange_txn', 'both', 'premium_turnover', 355299, '2026-03-01', 'NSE/FA/73061', 'indian-market-costs-and-contracts.md §2: ₹3,552.99/cr of premium'),
    ('NSE', 'index_option', 'ipft', 'both', 'premium_turnover', 1, '2026-03-01', 'NSE/FA/73061', 'indian-market-costs-and-contracts.md §3: ₹0.01/cr'),
    ('NSE', 'index_future', 'exchange_txn', 'both', 'turnover', 17300, '2024-10-01', 'NSE/FA/64323; NSE/FA/73061 (existing)', 'indian-market-costs-and-contracts.md §2: ₹173/cr'),
    ('NSE', 'index_future', 'ipft', 'both', 'turnover', 1000, '2024-10-01', 'NSE/FA/56129; NSE/FA/73061 (existing)', 'indian-market-costs-and-contracts.md §3: ₹10/cr from 2023-04-01'),
    ('NSE', 'index_future', 'exchange_txn', 'both', 'turnover', 18299, '2026-03-01', 'NSE/FA/73061', 'indian-market-costs-and-contracts.md §2: ₹182.99/cr'),
    ('NSE', 'index_future', 'ipft', 'both', 'turnover', 1, '2026-03-01', 'NSE/FA/73061', 'indian-market-costs-and-contracts.md §3: ₹0.01/cr'),
    ('NSE', 'stock_future', 'exchange_txn', 'both', 'turnover', 17300, '2024-10-01', 'NSE/FA/64323; NSE/FA/73061 (existing)', 'indian-market-costs-and-contracts.md §2: ₹173/cr'),
    ('NSE', 'stock_future', 'ipft', 'both', 'turnover', 1000, '2024-10-01', 'NSE/FA/56129; NSE/FA/73061 (existing)', 'indian-market-costs-and-contracts.md §3: ₹10/cr from 2023-04-01'),
    ('NSE', 'stock_future', 'exchange_txn', 'both', 'turnover', 18299, '2026-03-01', 'NSE/FA/73061', 'indian-market-costs-and-contracts.md §2: ₹182.99/cr'),
    ('NSE', 'stock_future', 'ipft', 'both', 'turnover', 1, '2026-03-01', 'NSE/FA/73061', 'indian-market-costs-and-contracts.md §3: ₹0.01/cr'),
    ('NSE', 'equity_intraday', 'exchange_txn', 'both', 'turnover', 29700, '2024-10-01', 'NSE/FA/64323; NSE/FA/73061 (existing)', 'indian-market-costs-and-contracts.md §2: ₹297/cr'),
    ('NSE', 'equity_intraday', 'ipft', 'both', 'turnover', 1000, '2024-10-01', 'NSE/FA/56129; NSE/FA/73061 (existing)', 'indian-market-costs-and-contracts.md §3: ₹10/cr from 2023-04-01'),
    ('NSE', 'equity_intraday', 'exchange_txn', 'both', 'turnover', 30699, '2026-03-01', 'NSE/FA/73061', 'indian-market-costs-and-contracts.md §2: ₹306.99/cr'),
    ('NSE', 'equity_intraday', 'ipft', 'both', 'turnover', 1, '2026-03-01', 'NSE/FA/73061', 'indian-market-costs-and-contracts.md §3: ₹0.01/cr'),
    ('NSE', 'equity_delivery', 'exchange_txn', 'both', 'turnover', 29700, '2024-10-01', 'NSE/FA/64323; NSE/FA/73061 (existing)', 'indian-market-costs-and-contracts.md §2: ₹297/cr'),
    ('NSE', 'equity_delivery', 'ipft', 'both', 'turnover', 1000, '2024-10-01', 'NSE/FA/56129; NSE/FA/73061 (existing)', 'indian-market-costs-and-contracts.md §3: ₹10/cr from 2023-04-01'),
    ('NSE', 'equity_delivery', 'exchange_txn', 'both', 'turnover', 30699, '2026-03-01', 'NSE/FA/73061', 'indian-market-costs-and-contracts.md §2: ₹306.99/cr'),
    ('NSE', 'equity_delivery', 'ipft', 'both', 'turnover', 1, '2026-03-01', 'NSE/FA/73061', 'indian-market-costs-and-contracts.md §3: ₹0.01/cr'),
    ('BSE', 'index_option', 'exchange_txn', 'both', 'premium_turnover', 325000, '2024-10-01', 'BSE 20240927-37', 'indian-market-costs-and-contracts.md §2: SENSEX and BANKEX options; SENSEX 50 options (₹500/cr) are not in the archive'),
    ('BSE', 'index_future', 'exchange_txn', 'both', 'turnover', 0, '2024-10-01', 'BSE 20240927-37', 'indian-market-costs-and-contracts.md §2: nil'),
    ('BSE', 'stock_future', 'exchange_txn', 'both', 'turnover', 0, '2024-10-01', 'BSE 20240927-37', 'indian-market-costs-and-contracts.md §2: nil'),
    ('BSE', 'equity_intraday', 'exchange_txn', 'both', 'turnover', 37500, '2022-12-01', 'BSE 20221109-7; BSE equity fees page', 'indian-market-costs-and-contracts.md §2: ₹375/cr flat'),
    ('BSE', 'equity_delivery', 'exchange_txn', 'both', 'turnover', 37500, '2022-12-01', 'BSE 20221109-7; BSE equity fees page', 'indian-market-costs-and-contracts.md §2: ₹375/cr flat');

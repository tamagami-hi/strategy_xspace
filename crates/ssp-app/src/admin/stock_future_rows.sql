insert into charge_rates (exchange, instrument_kind, component, side, basis, rate_ppb, effective_from, source, note)
select exchange, 'stock_future', component, side, 'settlement_value', rate_ppb, effective_from::date, source, note
from (values
    ('stt', 'both', 1000000, '2018-07-01', 'Business Standard 2018-08-28 (the CBDT to the Bombay High Court) and 2018-08-29 (the court upholds NSE''s levy); PhillipCapital''s FAQ on physically settled equity derivatives (unverified: secondary sources)', 'indian-market-costs-and-contracts.md §1: a stock future held to expiry is a delivery of shares; each side pays the equity delivery rate on settlement price × quantity (Q228)'),
    ('stamp_duty', 'buy', 150000, '2020-07-01', 'Indian Stamp Act 1899 as amended by the Finance Act 2019; NSE stamp duty page (equity delivery); PhillipCapital''s FAQ on physically settled equity derivatives (unverified: secondary source)', 'indian-market-costs-and-contracts.md §4: the purchaser of the shares delivered on a stock future held to expiry, as equity delivery (Q228)')
) as rates (component, side, rate_ppb, effective_from, source, note)
cross join (values ('NSE'), ('BSE')) as exchanges (exchange);

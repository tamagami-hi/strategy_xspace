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

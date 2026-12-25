alter table stock_splits add column event text
    check (event is null or (event in ('rights', 'demerger') and kind is not distinct from 'split'));

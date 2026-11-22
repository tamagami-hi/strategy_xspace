alter table runs add column fill_delay_seconds integer check (fill_delay_seconds >= 0);

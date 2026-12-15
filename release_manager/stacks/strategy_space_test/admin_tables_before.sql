-- The admin tables arrive from the live pre-deploy dump into a schema of their
-- own first: their rows name live users (verified_by, entered_by, updated_by),
-- and the test database holds no user but its own admin.
create schema ssp_import;
create table ssp_import.brokerage_plans (like public.brokerage_plans including defaults);
create table ssp_import.charge_rates (like public.charge_rates including defaults);
create table ssp_import.market_sessions (like public.market_sessions including defaults);
create table ssp_import.lot_sizes (like public.lot_sizes including defaults);
create table ssp_import.exchange_holidays (like public.exchange_holidays including defaults);
create table ssp_import.risk_free_rates (like public.risk_free_rates including defaults);
create table ssp_import.market_events (like public.market_events including defaults);
create table ssp_import.settings (like public.settings including defaults);
-- The spans arrive only from a dump that holds them (migration 0015 on); the
-- copy names each table the dump held in ssp_import.held.
create table ssp_import.market_event_spans (like public.market_event_spans including defaults);
create table ssp_import.full_weekend_sessions (like public.full_weekend_sessions including defaults);
create table ssp_import.held (name text primary key);

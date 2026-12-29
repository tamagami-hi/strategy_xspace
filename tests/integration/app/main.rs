#[path = "../support/app.rs"]
mod app;
#[path = "../support/archive.rs"]
mod archive;
mod clock {
    pub use ssp_core::clock::unix_second;
}
#[path = "../support/db.rs"]
mod db;
#[path = "../../support/expiry_afternoon.rs"]
mod expiry_afternoon;
#[path = "../support/http.rs"]
mod http;
#[path = "../support/keys.rs"]
mod keys;
#[path = "../../support/live_file.rs"]
mod live_file;
#[path = "../support/live_running.rs"]
mod live_running;
#[path = "../support/mcp.rs"]
mod mcp;
#[path = "../support/process.rs"]
mod process;
#[path = "../support/run_folder.rs"]
mod run_folder;
#[path = "../../unit/core/candles/scaled_days.rs"]
mod scaled_days;
#[path = "../support/span_days.rs"]
mod span_days;
#[path = "../support/strategy.rs"]
mod strategy;
#[path = "../../support/whatif_days.rs"]
mod whatif_days;
#[path = "../../support/whatif_files.rs"]
mod whatif_files;
#[path = "../../support/whatif_shares.rs"]
mod whatif_shares;
#[path = "../../support/whatif_world.rs"]
mod whatif_world;
#[path = "../support/worker_attribution.rs"]
mod worker_attribution;
#[path = "../support/worker_margin.rs"]
mod worker_margin;
#[path = "../support/worker_rows.rs"]
mod worker_rows;

mod access;
mod adjustments;
mod adjustments_counted;
mod adjustments_lost;
mod admin_accounts;
mod admin_audit;
mod admin_event_spans;
mod admin_events;
mod admin_forms;
mod admin_freezes;
mod admin_import;
mod admin_jobs;
mod admin_market;
mod admin_rate_check;
mod admin_rates_import;
mod admin_settings;
mod admin_storage;
mod admin_tables;
mod admin_users;
mod analyses;
mod analyses_compare;
mod analyses_list;
mod analyses_sweep;
mod analysis_delete;
mod analysis_delete_races;
mod attribution_follow;
mod binary;
mod brokerage_plans;
mod builder;
mod builder_retry;
mod candle_changed;
mod candle_refused;
mod charge_ties;
mod check;
mod check_attribution;
mod check_candles;
mod check_rates;
mod check_run;
mod check_run_ohlc;
mod check_scan;
mod check_signature;
mod check_span;
mod check_store;
mod check_whatif;
mod commit_races;
mod compression;
mod console;
mod copies;
mod days_left_out;
mod feed_role;
mod fill_delay;
mod freeze_runs;
mod fresh_start;
mod fresh_start_files;
mod hold;
mod holding_spans;
mod holdouts;
mod holdouts_copied_dates;
mod holdouts_copied_locks;
mod holdouts_family_dates;
mod holdouts_family_locks;
mod holdouts_in_flight;
mod holdouts_spent_dates;
mod holdouts_told;
mod isolation;
mod isolation_routes;
mod job_times;
mod jobs;
mod jobs_list;
mod jobs_named;
mod lapsed;
mod later_kind;
mod limits;
mod list_orders;
mod live_status;
mod lock_order;
mod login;
mod lot_days;
mod lot_refresh;
mod margin_follow;
mod margin_refused;
mod market_candle_bars;
mod market_candle_days;
mod market_candle_expiry;
mod market_data;
mod market_days;
mod market_days_sessions;
mod market_minutes;
mod market_open;
mod market_read;
mod market_read_margin;
mod market_read_margin_removed;
mod market_read_runner;
mod market_read_smile;
mod market_runs_from;
mod market_scan;
mod market_series;
mod market_stock_minutes;
mod mcp_access;
mod mcp_calls;
mod mcp_clients;
mod mcp_clients_table;
mod mcp_lists;
mod mcp_manuals;
mod mcp_market;
mod mcp_protocol;
mod mcp_refused;
mod mcp_research;
mod mcp_runs;
mod mcp_strategies;
mod migrations;
mod no_candle_reads;
mod open;
mod owner_named;
mod positions;
mod queue;
mod rate_import;
mod rate_rows;
mod removal_files;
mod replays;
mod results;
mod results_thinned;
mod room;
mod route_table;
mod run_delete;
mod run_slippage;
mod run_unknowns;
mod run_views;
mod run_wiring;
mod runs;
mod runs_accept;
mod runs_hybrid;
mod runs_hybrid_stock;
mod runs_hybrid_sweeps;
mod runs_ohlc;
mod runs_ohlc_bars;
mod runs_ohlc_holds;
mod runs_ohlc_refused;
mod runs_ohlc_sweeps;
mod runs_ohlc_trades;
mod runs_one_source;
mod runs_own_delta;
mod runs_pair;
mod runs_reads;
mod scan_gates;
mod scan_memory;
mod schema;
mod secrets;
mod seed;
mod seeds;
mod server;
mod session_days;
mod sessions;
mod sharing;
mod source_days;
mod special_runs;
mod special_sessions;
mod stand_ins;
mod stand_ins_stocks;
mod stock_option_kind;
mod stock_option_seed;
mod stock_splits;
mod stock_splits_admin;
mod store_jobs;
mod stored_document;
mod stored_metrics;
mod strategies;
mod strategy_delete;
mod strategy_hidden;
mod strategy_races;
mod strategy_underlyings;
mod sweep_ends;
mod sweep_job;
mod sweep_rank;
mod sweep_trial_routes;
mod sweep_trials;
mod sweep_validation;
mod sweeps;
mod teardown;
mod to_do;
mod underlyings;
mod view_metrics;
mod walk_forward;
mod walk_forward_held;
mod weekend_sessions;
mod what_if;
mod what_if_live;
mod whole_trades;
mod worker_files;

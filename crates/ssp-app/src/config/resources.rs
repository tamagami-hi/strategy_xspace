const APP_MEMORY_MIB: i64 = 3072;
const PROCESS_MEMORY_MIB: i64 = 96;
const SYSTEM_MEMORY_MIB: i64 = 96;
const POOL_MEMORY_MIB: i64 = 336;
const WHAT_IF_MEMORY_MIB: i64 = 48;
const REPLAY_USERS: i64 = 3;
const REPLAY_MEMORY_MIB: i64 = 160;
const BUILDER_MEMORY_MIB: i64 = 384;
const WORKER_MEMORY_MIB: i64 = 5120;
const ANALYSIS_MEMORY_MIB: i64 = 2048;

pub const REPLAYS_PER_USER: i64 = 2;
pub const MOST_REPLAYS: usize = (REPLAY_USERS * REPLAYS_PER_USER) as usize;

pub fn maximum(key: &str) -> Option<i64> {
    match key {
        "max_builder_jobs" | "max_jobs_per_user" => Some(
            (APP_MEMORY_MIB
                - PROCESS_MEMORY_MIB
                - SYSTEM_MEMORY_MIB
                - POOL_MEMORY_MIB
                - WHAT_IF_MEMORY_MIB
                - REPLAY_USERS * REPLAYS_PER_USER * REPLAY_MEMORY_MIB)
                / BUILDER_MEMORY_MIB,
        ),
        "max_analysis_jobs" => Some(WORKER_MEMORY_MIB / ANALYSIS_MEMORY_MIB),
        "max_replays_per_user" => Some(REPLAYS_PER_USER),
        _ => None,
    }
}

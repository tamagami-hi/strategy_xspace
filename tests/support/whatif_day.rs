use serde_json::json;

mod whatif_files;
mod whatif_world;

use whatif_world::{DAY, EXPIRY, World, holidays};

fn main() {
    let folder = std::env::args().nth(1).expect("the folder to make");
    let world = World::new();
    std::fs::rename(world.path(), &folder).expect("TMPDIR is on the folder's own disk");
    let shut: Vec<String> = holidays().iter().map(|row| row.date.to_string()).collect();
    let told = json!({"day": DAY.to_string(), "expiry": EXPIRY.to_string(), "holidays": shut});
    println!("{told}");
}

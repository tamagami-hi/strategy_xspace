pub mod added;
pub mod after;
pub mod after_report;
pub mod alike;
pub mod alone;
pub mod along;
pub mod along_spreads;
pub mod answered;
pub mod average;
pub mod back;
pub mod behind;
pub mod bend_report;
pub mod bends;
pub mod bends_beside;
pub mod bends_in_time;
pub mod bends_made;
pub mod bends_mean;
pub mod bends_read;
pub mod bent;
pub mod between;
pub mod blind;
pub mod breaks;
pub mod by_kind;
pub mod by_week;
pub mod by_year;
pub mod cells;
pub mod check;
pub mod choice;
pub mod choose;
pub mod clock;
pub mod cloud;
pub mod cooling;
pub mod cut;
pub mod day_parts;
pub mod days;
pub mod days_behind;
pub mod decay;
pub mod decay_report;
pub mod dials_report;
pub mod dice;
pub mod ends;
mod equations;
pub mod errors;
pub mod events;
pub mod fades;
pub mod fast;
pub mod follow;
pub mod followed;
pub mod following;
pub mod force;
pub mod forces;
pub mod form;
pub mod gaps;
pub mod given;
pub mod given_seen;
pub mod ground;
pub mod grown;
pub mod growth;
pub mod halt;
pub mod held;
pub mod hours_after;
pub mod how_many;
pub mod inputs;
pub mod judge;
pub mod judging;
pub mod known;
pub mod laid;
pub mod laid_report;
pub mod last_half;
pub mod last_half_seen;
pub mod last_hour;
pub mod like;
pub mod limits;
pub mod lines;
pub mod lock;
pub mod looking;
pub mod luck;
pub mod make;
pub mod mark;
pub mod marks;
pub mod measure;
pub mod memory;
pub mod monthly;
pub mod mover;
pub mod moves;
pub mod nights;
pub mod numbers;
pub mod one_day;
pub mod openings;
pub mod own;
pub mod own_part;
pub mod own_part_spells;
pub mod parts;
pub mod past;
pub mod past_day;
pub mod past_days;
pub mod past_file;
pub mod past_table;
pub mod paths;
pub mod paths_report;
pub mod pays;
pub mod peak;
pub mod peak_answer;
pub mod peaks;
pub mod picture;
mod picture_peak;
pub mod picture_report;
mod picture_steps;
pub mod picture_text;
mod picture_turns;
pub mod pin;
pub mod pivots;
pub mod planned;
pub mod played;
pub mod price;
pub mod priced;
pub mod priced_seen;
pub mod quotes;
pub mod ranges;
pub mod ranked;
pub mod reached;
pub mod real_way;
pub mod recorded;
pub mod redraw;
pub mod report;
pub mod rule;
pub mod rule_ends;
pub mod rules;
pub mod search;
pub mod seen;
pub mod share_days;
pub mod shares;
pub mod size;
pub mod small_seen;
pub mod smiles;
pub mod span;
pub mod spot;
mod spots;
pub mod spreads;
pub mod stacks;
pub mod start;
pub mod stays;
pub mod steps;
pub mod still;
pub mod stood;
pub mod swap;
pub mod ten;
pub mod ten_marks;
mod then;
pub mod threads;
pub mod times;
pub mod told;
pub mod turns;
pub mod two_clocks;
pub mod unread;
pub mod usual;
pub mod verdicts;
pub mod versions;
pub mod vix_along;
pub mod walk;
pub mod watch;
pub mod watch_file;
pub mod ways;
pub mod why;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/handed.rs"]
pub(crate) mod handed;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/made.rs"]
pub(crate) mod made;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/quoted.rs"]
pub(crate) mod quoted;

#[cfg(test)]
#[path = "../../../../tests/support/whatif_days.rs"]
pub(crate) mod whatif_days;

#[cfg(test)]
#[path = "../../../../tests/support/whatif_files.rs"]
mod whatif_files;

#[cfg(test)]
#[path = "../../../../tests/support/whatif_world.rs"]
pub(crate) mod whatif_world;

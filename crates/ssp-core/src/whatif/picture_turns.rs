use crate::whatif::picture_report::{Told, rounded, shown};
use crate::whatif::played::PlayedDay;
use crate::whatif::turns::{BACKS, Counted, DaysThatTurn, LEGS, Turns};
use serde_json::{Map, Value, json};

impl<D: PlayedDay> Told<'_, D> {
    pub(super) fn turns(&self, turns: &DaysThatTurn) -> Value {
        let of = |counted: &Counted| {
            let table = LEGS.iter().zip(counted.table).map(|(leg, row)| {
                let backs = BACKS.iter().zip(row);
                let backs = backs.map(|(back, count)| (back.to_string(), json!(count)));
                (
                    leg.to_string(),
                    json!(backs.collect::<Map<String, Value>>()),
                )
            });
            json!({
                "of": counted.of,
                "turned": counted.turned(),
                "by_leg_and_way_back": table.collect::<Map<String, Value>>(),
            })
        };
        let ways = |turned: &Turns| {
            json!({
                "down_and_up": of(&turned.ways[0]),
                "up_and_down": of(&turned.ways[1]),
                "either_way": turned.either,
            })
        };
        json!({
            "until": self.clock(turns.until - self.from()),
            "a_usual_day_s_move": turns.usual,
            "on_the_paths": ways(&turns.paths),
            "on_past_days": ways(&turns.past_days),
            "moves_beside_a_usual_day": {
                "on_the_paths": rounded(turns.sizes[0]),
                "on_past_days": rounded(turns.sizes[1]),
            },
        })
    }

    pub(super) fn turned(&self) -> Option<String> {
        let turns = self.picture.turns.as_ref().ok()?;
        let until = self.clock(turns.until - self.picture.paths.from);
        let least = shown(rounded(75.0 * turns.usual));
        let (paths, past) = (&turns.paths.ways, &turns.past_days.ways);
        let of = |way: usize| {
            let (drawn, then) = (&paths[way], &past[way]);
            let (turned, back) = (drawn.turned(), then.turned());
            format!(
                "{turned} of {} paths and {back} of {} past days",
                drawn.of, then.of
            )
        };
        Some(format!(
            "By {until} a fall of {least}% or more is taken back for three quarters or more on \
             {}; a rise on {}. The paths move {} of a usual day by India VIX until then, the \
             past days moved {} of theirs.",
            of(0),
            of(1),
            shown(rounded(turns.sizes[0])),
            shown(rounded(turns.sizes[1])),
        ))
    }
}

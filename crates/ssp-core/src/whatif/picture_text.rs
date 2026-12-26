use crate::whatif::picture::LINES;
use crate::whatif::picture_report::{NOT_IN_IT, NOT_TESTED, Told, rounded, shown, side_name};
use crate::whatif::played::PlayedDay;
use std::fmt::Write as _;

impl<D: PlayedDay> Told<'_, D> {
    pub fn text(&self) -> String {
        let (known, picture) = (self.known, self.picture);
        let marks = self.marks();
        let mut told = String::new();
        let mut say = |line: String| {
            told.push_str(line.trim_end());
            told.push('\n');
        };
        say(format!(
            "{} at {}, {NOT_TESTED}. Index {}, India VIX {}, {} trading {} to the expiry, \
             {} paths from {} past days.",
            known.date(),
            self.clock(0),
            shown(rounded(known.cut().moment.index)),
            shown(known.india_vix()),
            known.day().days_left,
            match known.day().days_left {
                1 => "day",
                _ => "days",
            },
            picture.paths.count,
            self.behind.alike().len(),
        ));
        say(format!("Not in it yet: {}.", NOT_IN_IT.join("; ")));
        if picture.paths.halted > 0 {
            let halted = picture.paths.halted;
            say(format!(
                "Trading halts on {halted} of the paths. They end there and count beyond all others on \
                 their side; a mean is unknown from there on."
            ));
        }
        let columns = |of: &dyn Fn(usize) -> Option<f64>| {
            marks.iter().fold(String::new(), |mut row, at| {
                let _ = write!(row, "{:>12}", shown(of(*at)));
                row
            })
        };
        let of = |values: &[f32], at: usize| rounded(f64::from(values[at]));
        let clocks = marks.iter().map(|at| format!("{:>12}", self.clock(*at)));
        let clocks: String = clocks.collect();
        say(String::new());
        say(format!("{:<24}{:>12}{clocks}", "", self.clock(0)));
        let edges = &picture.edges;
        for (name, values) in [
            ("index, upper edge", &edges.upper),
            ("index, middle", &edges.middle),
            ("index, lower edge", &edges.lower),
        ] {
            let now = shown(of(values, 0));
            say(format!(
                "{name:<24}{now:>12}{}",
                columns(&|at| of(values, at))
            ));
        }
        let came = |at: usize| self.day.closes(self.ends(at)).index;
        let now = shown(came(0));
        say(format!(
            "{:<24}{now:>12}{}",
            "index, what came",
            columns(&came)
        ));
        for drawn in &picture.options {
            let side = side_name(drawn.contract.side);
            let name = format!("{} {side}, what came", drawn.contract.strike);
            say(String::new());
            let now = shown(drawn.last);
            let real = |at: usize| self.real(drawn, at);
            say(format!("{name:<24}{now:>12}{}", columns(&real)));
            for (name, values) in [
                ("  upper edge", &drawn.edges.upper),
                ("  mean", &drawn.means),
                ("  lower edge", &drawn.edges.lower),
            ] {
                let now = shown(of(values, 0));
                say(format!(
                    "{name:<24}{now:>12}{}",
                    columns(&|at| of(values, at))
                ));
            }
        }
        say(String::new());
        self.steps_text().into_iter().for_each(&mut say);
        say(String::new());
        self.peaks_text().into_iter().for_each(&mut say);
        say(String::new());
        let heads = ["close", "lowest", "at", "highest", "at", "in an hour"];
        let heads: String = heads.iter().map(|head| format!("{head:>12}")).collect();
        say(format!("{:<24}{heads}", "the lines"));
        for (name, line) in LINES.iter().zip(&picture.lines) {
            let rows = [("index", Some(line.index)), ("straddle", line.straddle)];
            for (what, row) in rows {
                let Some(row) = row else { continue };
                let level = |level: f32| shown(rounded(f64::from(level)));
                say(format!(
                    "{:<24}{:>12}{:>12}{:>12}{:>12}{:>12}{:>12}",
                    format!("{name}, {what}"),
                    level(row.close),
                    level(row.lowest.level),
                    self.clock(row.lowest.minute),
                    level(row.highest.level),
                    self.clock(row.highest.minute),
                    level(row.within_an_hour),
                ));
            }
        }
        if let Some(turned) = self.turned() {
            told.push('\n');
            told.push_str(&turned);
            told.push('\n');
        }
        told
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/picture_text.rs"]
mod tests;

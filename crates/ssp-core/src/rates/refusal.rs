use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Whole,
    Line(usize),
    Entry(usize),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub struct Refusal {
    pub file: &'static str,
    pub place: Place,
    pub field: Option<&'static str>,
    pub problem: String,
}

impl Refusal {
    pub fn whole(file: &'static str, problem: &str) -> Self {
        Self::at(file, Place::Whole, None, problem)
    }

    pub fn at(
        file: &'static str,
        place: Place,
        field: Option<&'static str>,
        problem: &str,
    ) -> Self {
        Self {
            file,
            place,
            field,
            problem: problem.to_string(),
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.file)?;
        match self.place {
            Place::Whole => {}
            Place::Line(line) => write!(formatter, " line {line}")?,
            Place::Entry(entry) => write!(formatter, " entry {entry}")?,
        }
        if let Some(field) = self.field {
            write!(formatter, ", {field}")?;
        }
        write!(formatter, ": {}", self.problem)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SweepError {
    #[error("{0:?} is not a plain decimal")]
    NotDecimal(String),
    #[error("a sweep bound is too large or too precise to expand exactly")]
    TooPrecise,
    #[error("from is greater than to")]
    FromAboveTo,
    #[error("step is not above 0")]
    StepNotPositive,
    #[error("{found} is above the limit of {limit}")]
    TooMany { found: u128, limit: usize },
    #[error("a sweep names no parameter")]
    NoParameters,
    #[error("parameter {0} has no sweep values")]
    NoValues(String),
    #[error("parameter {0} repeats a sweep value")]
    RepeatedValue(String),
    #[error("a sweep names the undeclared parameter {0}")]
    Undeclared(String),
    #[error("a random sweep draws at least one sample")]
    NoSamples,
    #[error("{samples} samples are more than the {combinations} combinations")]
    SamplesAboveGrid { samples: usize, combinations: u128 },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SplitError {
    #[error("the in-sample, the out-of-sample and the step are each at least one day")]
    EmptyWindow,
    #[error("a step of {step} days overlaps out-of-sample windows of {out_of_sample} days")]
    OverlappingWindows { step: usize, out_of_sample: usize },
    #[error("{days} days hold no window, which needs {needed}")]
    NoWindow { days: usize, needed: usize },
    #[error("an embargo of {embargo} sessions is under the longest holding of {longest}")]
    EmbargoTooShort { embargo: usize, longest: usize },
    #[error("{groups} groups do not fit {days} days")]
    GroupsAboveDays { groups: usize, days: usize },
    #[error("{test_groups} test groups do not split {groups} groups")]
    UnevenSplit { groups: usize, test_groups: usize },
    #[error("{0} groups cannot be halved")]
    OddGroups(usize),
    #[error("{found} combinations are above the limit of {limit}")]
    TooManySplits { found: u128, limit: usize },
}

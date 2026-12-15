#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    BuilderRun,
    Sweep,
    WalkForward,
    Analysis,
    MarketRead,
    Transcode,
    RegistryCheck,
    LotRefresh,
    RateImport,
}

impl Kind {
    pub const ALL: [Self; 9] = [
        Self::BuilderRun,
        Self::Sweep,
        Self::WalkForward,
        Self::Analysis,
        Self::MarketRead,
        Self::Transcode,
        Self::RegistryCheck,
        Self::LotRefresh,
        Self::RateImport,
    ];

    pub const BUILDERS: [Self; 4] = [
        Self::BuilderRun,
        Self::Sweep,
        Self::WalkForward,
        Self::MarketRead,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::BuilderRun => "builder_run",
            Self::Sweep => "sweep",
            Self::WalkForward => "walk_forward",
            Self::Analysis => "analysis",
            Self::MarketRead => "market_read",
            Self::Transcode => "transcode",
            Self::RegistryCheck => "registry_check",
            Self::LotRefresh => "lot_refresh",
            Self::RateImport => "rate_import",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

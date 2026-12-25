use crate::exchange::Exchange;
use crate::tables::{ChargeBasis, ChargeComponent, ChargeSide, InstrumentKind};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serializer};

pub(super) trait Named: Sized {
    fn named(&self) -> &'static str;
    fn of_name(name: &str) -> Option<Self>;
}

macro_rules! named {
    ($($kind:ty),+) => {
        $(impl Named for $kind {
            fn named(&self) -> &'static str {
                self.name()
            }

            fn of_name(name: &str) -> Option<Self> {
                Self::from_name(name)
            }
        })+
    };
}

named!(
    Exchange,
    InstrumentKind,
    ChargeComponent,
    ChargeSide,
    ChargeBasis
);

pub(super) fn serialize<T: Named, S: Serializer>(
    value: &T,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(value.named())
}

pub(super) fn deserialize<'de, T: Named, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<T, D::Error> {
    let name = String::deserialize(deserializer)?;
    T::of_name(&name).ok_or_else(|| D::Error::custom(format!("{name} names no known value")))
}

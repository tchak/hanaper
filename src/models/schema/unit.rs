use laravel::Enum;
use serde::{Deserialize, Serialize};

use super::Schema;

/// What a number is counted in. The units of a dimension are worth each other by exact ratios,
/// so what was counted in one can be counted in another: see `Schema::update_node`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    #[serde(rename = "mm")]
    Millimetre,
    #[serde(rename = "cm")]
    Centimetre,
    #[serde(rename = "m")]
    Metre,
    #[serde(rename = "km")]
    Kilometre,
    #[serde(rename = "g")]
    Gram,
    #[serde(rename = "kg")]
    Kilogram,
    #[serde(rename = "t")]
    Tonne,
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Year,
    #[serde(rename = "m2")]
    SquareMetre,
    #[serde(rename = "ha")]
    Hectare,
    #[serde(rename = "km2")]
    SquareKilometre,
    #[serde(rename = "l")]
    Litre,
    #[serde(rename = "m3")]
    CubicMetre,
    Percent,
}

/// What a unit measures. A time counted in months or years is none counted in days: a month
/// is not worth a set number of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Dimension {
    Length,
    Mass,
    Duration,
    CalendarDuration,
    Area,
    Volume,
    Percent,
}

impl Unit {
    /// The units, each dimension's together, from the smallest to the largest.
    pub const ALL: [Unit; 19] = [
        Unit::Millimetre,
        Unit::Centimetre,
        Unit::Metre,
        Unit::Kilometre,
        Unit::Gram,
        Unit::Kilogram,
        Unit::Tonne,
        Unit::Minute,
        Unit::Hour,
        Unit::Day,
        Unit::Week,
        Unit::Month,
        Unit::Year,
        Unit::SquareMetre,
        Unit::Hectare,
        Unit::SquareKilometre,
        Unit::Litre,
        Unit::CubicMetre,
        Unit::Percent,
    ];

    pub fn dimension(self) -> Dimension {
        use Unit::*;

        match self {
            Millimetre | Centimetre | Metre | Kilometre => Dimension::Length,
            Gram | Kilogram | Tonne => Dimension::Mass,
            Minute | Hour | Day | Week => Dimension::Duration,
            Month | Year => Dimension::CalendarDuration,
            SquareMetre | Hectare | SquareKilometre => Dimension::Area,
            Litre | CubicMetre => Dimension::Volume,
            Percent => Dimension::Percent,
        }
    }

    /// How many of the smallest unit of its dimension it is worth.
    pub fn ratio(self) -> u32 {
        use Unit::*;

        match self {
            Millimetre | Gram | Minute | Month | SquareMetre | Litre | Percent => 1,
            Centimetre => 10,
            Metre | Kilogram | CubicMetre => 1_000,
            Kilometre | Tonne | SquareKilometre => 1_000_000,
            Hour => 60,
            Day => 60 * 24,
            Week => 60 * 24 * 7,
            Year => 12,
            Hectare => 10_000,
        }
    }

    /// What it is written as after a number, where every language writes it the same: a time is
    /// spelled out, and a percentage has a space ahead of its sign or not.
    pub fn symbol(self) -> Option<&'static str> {
        use Unit::*;

        match self {
            Millimetre => Some("mm"),
            Centimetre => Some("cm"),
            Metre => Some("m"),
            Kilometre => Some("km"),
            Gram => Some("g"),
            Kilogram => Some("kg"),
            Tonne => Some("t"),
            SquareMetre => Some("m²"),
            Hectare => Some("ha"),
            SquareKilometre => Some("km²"),
            Litre => Some("L"),
            CubicMetre => Some("m³"),
            Minute | Hour | Day | Week | Month | Year | Percent => None,
        }
    }

    /// Whether what is counted in it can be counted in the other.
    pub fn converts_to(self, other: Unit) -> bool {
        self.dimension() == other.dimension()
    }

    /// The number, which is counted in it, as the other unit counts it with so many decimals: the
    /// closest at or below it, and the closest at or above it, which are the same when the other
    /// counts it exactly. None when it is out of reach. It is worked out in whole numbers, so
    /// 0.07 m are 7 cm, where 0.07 × 100 is not quite.
    pub fn count_in(self, number: f64, other: Unit, decimals: usize) -> Option<(f64, f64)> {
        let power = |decimals: usize| 10_i128.pow(decimals as u32);

        if !number.is_finite() {
            return None;
        }

        // The whole part is exact as it is: only the decimals have to be rounded.
        let thousandths = (number.fract() * power(Schema::MAX_DECIMALS) as f64).round() as i128;
        let counted = (number.trunc() as i128)
            .checked_mul(power(Schema::MAX_DECIMALS))?
            .checked_add(thousandths)?
            .checked_mul(i128::from(self.ratio()))?;
        // What the last of the decimals is worth.
        let step = i128::from(other.ratio()) * power(Schema::MAX_DECIMALS.checked_sub(decimals)?);

        let below = counted.div_euclid(step);
        let above = below + i128::from(counted.rem_euclid(step) != 0);
        let written = |steps: i128| steps as f64 / power(decimals) as f64;

        Some((written(below), written(above)))
    }
}

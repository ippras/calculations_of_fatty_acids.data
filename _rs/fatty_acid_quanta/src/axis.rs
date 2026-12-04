//! Оси свёртки и схемы окон (спецификация свёртки, разделы 4 и 5).

use std::fmt;
use std::str::FromStr;

use anyhow::{bail, Context, Result};
use clap::ValueEnum;
use serde::Serialize;

use crate::fatty_acid::FattyAcid;

/// Ось, вдоль которой строится профиль.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "snake_case")]
pub enum Axis {
    /// nCFA: число атомов углерода в цепи (все ЖК)
    ChainLength,
    /// nUFA: число ненасыщенных связей (все ЖК)
    UnsaturatedBonds,
    /// UFA-n: позиция ближайшей к метильному концу связи, ω-n (только ненасыщенные ЖК)
    OmegaPosition,
    /// UFA+n: позиция ближайшей к карбоксильному концу связи, Δn (только ненасыщенные ЖК)
    DeltaPosition,
}

impl Axis {
    /// Оси позиций считаются только по ненасыщенным ЖК.
    pub fn is_position(self) -> bool {
        matches!(self, Axis::OmegaPosition | Axis::DeltaPosition)
    }
}

/// Схема окон объединения (pooling).
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "snake_case")]
pub enum WindowScheme {
    /// Каждая категория — своё окно, объединения нет
    Identity,
    /// Принятые классы: SCFA/MCFA/LCFA/VLCFA для nCFA, SFA/MUFA/PUFA для nUFA
    Classes,
}

/// Классы по длине цепи.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum ChainLengthClass {
    /// SCFA
    Short,
    /// MCFA
    Medium,
    /// LCFA
    Long,
    /// VLCFA
    VeryLong,
}

/// Классы по числу ненасыщенных связей.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum UnsaturationClass {
    /// SFA
    Saturated,
    /// MUFA
    Monounsaturated,
    /// PUFA
    Polyunsaturated,
}

/// Категория на оси. Порядок вариантов и значений — естественный порядок
/// спецификации (используется при ничьих и для сортировки).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Group {
    /// `{n}CFA`
    ChainLength(u8),
    /// SCFA, MCFA, LCFA, VLCFA
    ChainLengthClass(ChainLengthClass),
    /// `{n}UFA`
    UnsaturatedBonds(u8),
    /// SFA, MUFA, PUFA
    UnsaturationClass(UnsaturationClass),
    /// `UFA-{n}`
    OmegaPosition(u8),
    /// `UFA+{n}`
    DeltaPosition(u8),
}

/// Краткая запись категории: `18CFA`, `MCFA`, `2UFA`, `MUFA`, `UFA-9`, `UFA+9`.
impl fmt::Display for Group {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Group::ChainLength(chain_length) => write!(formatter, "{chain_length}CFA"),
            Group::ChainLengthClass(class) => formatter.write_str(match class {
                ChainLengthClass::Short => "SCFA",
                ChainLengthClass::Medium => "MCFA",
                ChainLengthClass::Long => "LCFA",
                ChainLengthClass::VeryLong => "VLCFA",
            }),
            Group::UnsaturatedBonds(count) => write!(formatter, "{count}UFA"),
            Group::UnsaturationClass(class) => formatter.write_str(match class {
                UnsaturationClass::Saturated => "SFA",
                UnsaturationClass::Monounsaturated => "MUFA",
                UnsaturationClass::Polyunsaturated => "PUFA",
            }),
            Group::OmegaPosition(position) => write!(formatter, "UFA-{position}"),
            Group::DeltaPosition(position) => write!(formatter, "UFA+{position}"),
        }
    }
}

/// Верхние границы классов по длине цепи (включительно): SCFA, MCFA, LCFA.
/// Всё, что длиннее, — VLCFA. По умолчанию 5, 12, 21 (SCFA 2–5, MCFA 6–12,
/// LCFA 13–21, VLCFA от 22). Граница C12 влияет на кокос, пальмоядро, бабассу.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainLengthBoundaries {
    pub short_maximum: u8,
    pub medium_maximum: u8,
    pub long_maximum: u8,
}

impl ChainLengthBoundaries {
    pub fn class_of(&self, chain_length: u8) -> ChainLengthClass {
        if chain_length <= self.short_maximum {
            ChainLengthClass::Short
        } else if chain_length <= self.medium_maximum {
            ChainLengthClass::Medium
        } else if chain_length <= self.long_maximum {
            ChainLengthClass::Long
        } else {
            ChainLengthClass::VeryLong
        }
    }
}

impl Default for ChainLengthBoundaries {
    fn default() -> Self {
        Self {
            short_maximum: 5,
            medium_maximum: 12,
            long_maximum: 21,
        }
    }
}

impl FromStr for ChainLengthBoundaries {
    type Err = String;

    /// Формат `5,12,21`.
    fn from_str(text: &str) -> std::result::Result<Self, String> {
        let values = text
            .split(',')
            .map(|part| {
                part.trim()
                    .parse::<u8>()
                    .map_err(|error| format!("{part:?}: {error}"))
            })
            .collect::<std::result::Result<Vec<u8>, String>>()?;
        if values.len() != 3 {
            return Err(format!("нужны три числа через запятую, получено {}", values.len()));
        }
        if !(values[0] < values[1] && values[1] < values[2]) {
            return Err("границы должны строго возрастать".to_string());
        }
        Ok(Self {
            short_maximum: values[0],
            medium_maximum: values[1],
            long_maximum: values[2],
        })
    }
}

/// Ось вместе со схемой окон.
#[derive(Debug, Clone, Copy)]
pub struct AxisConfiguration {
    pub axis: Axis,
    pub window_scheme: WindowScheme,
    pub chain_length_boundaries: ChainLengthBoundaries,
}

impl AxisConfiguration {
    /// Схемы окон для осей позиций пока не определены (раздел 4.1 спецификации).
    pub fn validate(&self) -> Result<()> {
        if self.axis.is_position() && self.window_scheme != WindowScheme::Identity {
            bail!("для осей позиций связей доступна только схема identity");
        }
        Ok(())
    }

    /// Категория, в которую попадает кислота. `None` — кислота не участвует
    /// в оси (насыщенная кислота на осях позиций).
    pub fn group_of(&self, fatty_acid: &FattyAcid) -> Result<Option<Group>> {
        let group = match self.axis {
            Axis::ChainLength => Some(match self.window_scheme {
                WindowScheme::Identity => Group::ChainLength(fatty_acid.chain_length),
                WindowScheme::Classes => Group::ChainLengthClass(
                    self.chain_length_boundaries.class_of(fatty_acid.chain_length),
                ),
            }),
            Axis::UnsaturatedBonds => {
                let count = u8::try_from(fatty_acid.unsaturated_bonds.len())
                    .context("слишком много ненасыщенных связей")?;
                Some(match self.window_scheme {
                    WindowScheme::Identity => Group::UnsaturatedBonds(count),
                    WindowScheme::Classes => Group::UnsaturationClass(match count {
                        0 => UnsaturationClass::Saturated,
                        1 => UnsaturationClass::Monounsaturated,
                        _ => UnsaturationClass::Polyunsaturated,
                    }),
                })
            }
            Axis::OmegaPosition => {
                let positions = validated_positions(fatty_acid)?;
                // ω-n: номер атома углерода ближайшей к метильному концу связи,
                // считая от метильного конца. Для связи Δp в цепи из C атомов n = C − p.
                positions
                    .iter()
                    .max()
                    .map(|&position| Group::OmegaPosition(fatty_acid.chain_length - position))
            }
            Axis::DeltaPosition => {
                let positions = validated_positions(fatty_acid)?;
                // Δn: связь, ближайшая к карбоксильному концу (положения явные).
                positions.iter().min().map(|&position| Group::DeltaPosition(position))
            }
        };
        Ok(group)
    }
}

/// Положения связей: каждая должна лежать между атомами цепи (1 ≤ p < C).
fn validated_positions(fatty_acid: &FattyAcid) -> Result<Vec<u8>> {
    fatty_acid
        .unsaturated_bonds
        .iter()
        .map(|bond| {
            if bond.position == 0 || bond.position >= fatty_acid.chain_length {
                bail!(
                    "положение связи {} вне цепи длиной {}",
                    bond.position,
                    fatty_acid.chain_length
                );
            }
            Ok(bond.position)
        })
        .collect::<Result<Vec<u8>>>()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn configuration(axis: Axis, window_scheme: WindowScheme) -> AxisConfiguration {
        AxisConfiguration {
            axis,
            window_scheme,
            chain_length_boundaries: ChainLengthBoundaries::default(),
        }
    }

    fn group(axis: Axis, window_scheme: WindowScheme, chain_length: u8, positions: &[u8]) -> Option<Group> {
        configuration(axis, window_scheme)
            .group_of(&FattyAcid::new(chain_length, positions))
            .unwrap()
    }

    #[test]
    fn chain_length_classes() {
        let classes = |chain_length| group(Axis::ChainLength, WindowScheme::Classes, chain_length, &[]);
        assert_eq!(classes(4), Some(Group::ChainLengthClass(ChainLengthClass::Short)));
        assert_eq!(classes(12), Some(Group::ChainLengthClass(ChainLengthClass::Medium)));
        assert_eq!(classes(13), Some(Group::ChainLengthClass(ChainLengthClass::Long)));
        assert_eq!(classes(22), Some(Group::ChainLengthClass(ChainLengthClass::VeryLong)));
    }

    #[test]
    fn unsaturation_classes() {
        let classes = |positions: &[u8]| group(Axis::UnsaturatedBonds, WindowScheme::Classes, 18, positions);
        assert_eq!(classes(&[]), Some(Group::UnsaturationClass(UnsaturationClass::Saturated)));
        assert_eq!(classes(&[9]), Some(Group::UnsaturationClass(UnsaturationClass::Monounsaturated)));
        assert_eq!(classes(&[9, 12, 15]), Some(Group::UnsaturationClass(UnsaturationClass::Polyunsaturated)));
    }

    #[test]
    fn omega_positions() {
        let omega = |chain_length, positions: &[u8]| group(Axis::OmegaPosition, WindowScheme::Identity, chain_length, positions);
        assert_eq!(omega(18, &[]), None);
        assert_eq!(omega(18, &[9]), Some(Group::OmegaPosition(9))); // олеиновая 18:1 n-9
        assert_eq!(omega(16, &[9]), Some(Group::OmegaPosition(7))); // пальмитолеиновая 16:1 n-7
        assert_eq!(omega(18, &[9, 12]), Some(Group::OmegaPosition(6))); // линолевая n-6
        assert_eq!(omega(18, &[9, 12, 15]), Some(Group::OmegaPosition(3))); // α-линоленовая n-3
    }

    #[test]
    fn delta_positions() {
        let delta = |chain_length, positions: &[u8]| group(Axis::DeltaPosition, WindowScheme::Identity, chain_length, positions);
        assert_eq!(delta(18, &[]), None);
        assert_eq!(delta(18, &[9, 12]), Some(Group::DeltaPosition(9)));
        assert_eq!(delta(20, &[5, 8, 11, 14]), Some(Group::DeltaPosition(5)));
    }

    #[test]
    fn position_outside_chain_is_error() {
        let result = configuration(Axis::OmegaPosition, WindowScheme::Identity)
            .group_of(&FattyAcid::new(18, &[18]));
        assert!(result.is_err());
    }

    #[test]
    fn classes_are_not_defined_for_positions() {
        assert!(configuration(Axis::OmegaPosition, WindowScheme::Classes).validate().is_err());
        assert!(configuration(Axis::ChainLength, WindowScheme::Classes).validate().is_ok());
    }

    #[test]
    fn group_display() {
        assert_eq!(Group::ChainLength(18).to_string(), "18CFA");
        assert_eq!(Group::ChainLengthClass(ChainLengthClass::VeryLong).to_string(), "VLCFA");
        assert_eq!(Group::UnsaturatedBonds(2).to_string(), "2UFA");
        assert_eq!(Group::UnsaturationClass(UnsaturationClass::Monounsaturated).to_string(), "MUFA");
        assert_eq!(Group::OmegaPosition(9).to_string(), "UFA-9");
        assert_eq!(Group::DeltaPosition(9).to_string(), "UFA+9");
    }

    #[test]
    fn boundaries_parse() {
        assert_eq!("5,12,21".parse::<ChainLengthBoundaries>().unwrap(), ChainLengthBoundaries::default());
        assert!("5,12".parse::<ChainLengthBoundaries>().is_err());
        assert!("12,5,21".parse::<ChainLengthBoundaries>().is_err());
    }
}

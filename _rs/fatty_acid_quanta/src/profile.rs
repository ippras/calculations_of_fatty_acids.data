//! Свёртка одного профиля: проекция на ось, объединение, квантование
//! (спецификация свёртки, разделы 2–4).

use std::collections::BTreeMap;
use std::fmt;

use anyhow::Result;
use serde::Serialize;

use crate::axis::{AxisConfiguration, Group};
use crate::fatty_acid::FattyAcid;
use crate::quantization::quantize;

/// Строка профиля: кислоты и их общее значение. `None` — значение не указано,
/// строка в расчёте не участвует. Пустой список кислот (пустая ячейка) —
/// «неопределённые» кислоты: их значение входит в общую сумму профиля, но в
/// метке не участвует (как насыщенные на осях позиций). Если кислот несколько
/// и их группы на оси различаются, состояния профиля нет.
#[derive(Debug)]
pub struct ProfileEntry {
    pub fatty_acids: Vec<FattyAcid>,
    pub value: Option<f64>,
}

/// Кванты одной группы.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GroupQuanta {
    pub group: Group,
    pub quanta: u32,
}

/// Состояние профиля целиком: группы с ненулевым числом квантов в
/// естественном порядке. Сумма квантов равна `quanta_count`.
/// Одинаково для всех строк профиля.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct QuantaState {
    pub quanta_count: u32,
    pub groups: Vec<GroupQuanta>,
}

/// Краткая запись: `SFA:1/4 MUFA:2/4 PUFA:1/4` (`{группа}:{кванты}/{N}`).
impl fmt::Display for QuantaState {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, group_quanta) in self.groups.iter().enumerate() {
            if index > 0 {
                formatter.write_str(" ")?;
            }
            write!(
                formatter,
                "{}:{}/{}",
                group_quanta.group, group_quanta.quanta, self.quanta_count
            )?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ConvolutionConfiguration {
    pub axis_configuration: AxisConfiguration,
    /// `N`: число квантов
    pub quanta_count: u32,
    /// Для осей позиций: если ненасыщенные ЖК составляют меньше этой доли
    /// (в процентах) от всех, состояния нет (спецификация тегов, раздел 4.3).
    pub minimum_unsaturated_share: f64,
}

/// Состояние профиля. `None` — состояния нет: сумма значений равна нулю,
/// (оси позиций) ненасыщенных слишком мало, или в какой-то строке несколько
/// кислот из разных групп.
/// Строки без значения в расчёте не учитываются, но принадлежат профилю.
/// Кислоты, не участвующие в оси (насыщенные на осях позиций), и
/// неопределённые кислоты (пустая ячейка) входят только в общую сумму.
pub fn convolve_profile(
    entries: &[ProfileEntry],
    configuration: &ConvolutionConfiguration,
) -> Result<Option<QuantaState>> {
    // значения по категориям (нормировка на сумму по оси — при квантовании)
    let mut values: BTreeMap<Group, f64> = BTreeMap::new();
    let mut total = 0.0;
    let mut axis_total = 0.0;
    for entry in entries {
        let Some(value) = entry.value else {
            continue;
        };
        // Группа строки: общая для всех её кислот, иначе отнести значение некуда.
        // У неопределённых кислот (пустая ячейка) группы нет
        let entry_group = match entry.fatty_acids.split_first() {
            None => None,
            Some((first_fatty_acid, other_fatty_acids)) => {
                let first_group = configuration.axis_configuration.group_of(first_fatty_acid)?;
                for fatty_acid in other_fatty_acids {
                    if configuration.axis_configuration.group_of(fatty_acid)? != first_group {
                        return Ok(None);
                    }
                }
                first_group
            }
        };
        total += value;
        if let Some(group) = entry_group {
            axis_total += value;
            *values.entry(group).or_insert(0.0) += value;
        }
    }

    if total <= 0.0 || axis_total <= 0.0 {
        return Ok(None);
    }
    if configuration.axis_configuration.axis.is_position()
        && axis_total / total * 100.0 < configuration.minimum_unsaturated_share
    {
        return Ok(None);
    }

    let groups = quantize(&values, configuration.quanta_count)
        .into_iter()
        .filter(|&(_, quanta)| quanta > 0)
        .map(|(group, quanta)| GroupQuanta { group, quanta })
        .collect();
    Ok(Some(QuantaState {
        quanta_count: configuration.quanta_count,
        groups,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::axis::{
        Axis, ChainLengthBoundaries, ChainLengthClass, UnsaturationClass, WindowScheme,
    };

    fn configuration(axis: Axis, window_scheme: WindowScheme) -> ConvolutionConfiguration {
        ConvolutionConfiguration {
            axis_configuration: AxisConfiguration {
                axis,
                window_scheme,
                chain_length_boundaries: ChainLengthBoundaries::default(),
            },
            quanta_count: 4,
            minimum_unsaturated_share: 10.0,
        }
    }

    fn entries(rows: Vec<(u8, Vec<u8>, Option<f64>)>) -> Vec<ProfileEntry> {
        rows.into_iter()
            .map(|(chain_length, positions, value)| ProfileEntry {
                fatty_acids: vec![FattyAcid::new(chain_length, &positions)],
                value,
            })
            .collect()
    }

    /// Lupinus mutabilis, Triacylglycerol([1,2,3]), Experimental.
    fn lupin() -> Vec<ProfileEntry> {
        entries(vec![
            (16, vec![], Some(0.3213)),
            (16, vec![9], Some(0.0111)),
            (18, vec![], Some(0.1983)),
            (18, vec![9], Some(1.314)),
            (18, vec![9, 12], Some(1.0113)),
            (18, vec![9, 12, 15], Some(0.0858)),
            (20, vec![], Some(0.0312)),
            (22, vec![], Some(0.0222)),
            (24, vec![], Some(0.0048)),
        ])
    }

    fn state(groups: Vec<(Group, u32)>) -> Option<QuantaState> {
        Some(QuantaState {
            quanta_count: 4,
            groups: groups
                .into_iter()
                .map(|(group, quanta)| GroupQuanta { group, quanta })
                .collect(),
        })
    }

    #[test]
    fn lupin_unsaturation_classes() {
        // SFA 19,3 %, MUFA 44,2 %, PUFA 36,6 % → 1 / 2 / 1
        let result = convolve_profile(&lupin(), &configuration(Axis::UnsaturatedBonds, WindowScheme::Classes)).unwrap();
        assert_eq!(
            result,
            state(vec![
                (Group::UnsaturationClass(UnsaturationClass::Saturated), 1),
                (Group::UnsaturationClass(UnsaturationClass::Monounsaturated), 2),
                (Group::UnsaturationClass(UnsaturationClass::Polyunsaturated), 1),
            ])
        );
    }

    #[test]
    fn compact_notation() {
        let classes = convolve_profile(&lupin(), &configuration(Axis::UnsaturatedBonds, WindowScheme::Classes)).unwrap().unwrap();
        assert_eq!(classes.to_string(), "SFA:1/4 MUFA:2/4 PUFA:1/4");
        let omega = convolve_profile(&lupin(), &configuration(Axis::OmegaPosition, WindowScheme::Identity)).unwrap().unwrap();
        assert_eq!(omega.to_string(), "UFA-6:2/4 UFA-9:2/4");
    }

    #[test]
    fn lupin_chain_length_classes() {
        // группа без квантов (VLCFA 0,9 %) в состояние не попадает
        let result = convolve_profile(&lupin(), &configuration(Axis::ChainLength, WindowScheme::Classes)).unwrap();
        assert_eq!(result, state(vec![(Group::ChainLengthClass(ChainLengthClass::Long), 4)]));
    }

    #[test]
    fn lupin_omega_positions() {
        // ω-3 3,5 %, ω-6 41,8 %, ω-7 0,5 %, ω-9 54,2 % → 0 / 2 / 0 / 2
        let result = convolve_profile(&lupin(), &configuration(Axis::OmegaPosition, WindowScheme::Identity)).unwrap();
        assert_eq!(
            result,
            state(vec![(Group::OmegaPosition(6), 2), (Group::OmegaPosition(9), 2)])
        );
    }

    #[test]
    fn quanta_sum_to_quanta_count() {
        for axis in [Axis::ChainLength, Axis::UnsaturatedBonds, Axis::OmegaPosition, Axis::DeltaPosition] {
            let result = convolve_profile(&lupin(), &configuration(axis, WindowScheme::Identity)).unwrap();
            let sum: u32 = result.unwrap().groups.iter().map(|group| group.quanta).sum();
            assert_eq!(sum, 4);
        }
    }

    #[test]
    fn missing_value_is_skipped() {
        let mut profile = lupin();
        profile[6].value = None;
        let result = convolve_profile(&profile, &configuration(Axis::ChainLength, WindowScheme::Identity)).unwrap();
        let sum: u32 = result.unwrap().groups.iter().map(|group| group.quanta).sum();
        assert_eq!(sum, 4);
    }

    #[test]
    fn almost_saturated_profile_has_no_position_state() {
        let profile = entries(vec![
            (16, vec![], Some(60.0)),
            (18, vec![], Some(35.0)),
            (18, vec![9], Some(5.0)),
        ]);
        let result = convolve_profile(&profile, &configuration(Axis::OmegaPosition, WindowScheme::Identity)).unwrap();
        assert_eq!(result, None);
    }

    #[test]
    fn empty_profile_has_no_state() {
        let profile = entries(vec![(16, vec![], Some(0.0))]);
        let result = convolve_profile(&profile, &configuration(Axis::ChainLength, WindowScheme::Identity)).unwrap();
        assert_eq!(result, None);
    }

    #[test]
    fn several_acids_of_one_group_are_accepted() {
        let profile = vec![
            ProfileEntry {
                fatty_acids: vec![FattyAcid::new(16, &[9]), FattyAcid::new(18, &[9])],
                value: Some(1.0),
            },
            ProfileEntry {
                fatty_acids: vec![FattyAcid::new(18, &[]), FattyAcid::new(16, &[])],
                value: Some(1.0),
            },
        ];
        let result = convolve_profile(&profile, &configuration(Axis::UnsaturatedBonds, WindowScheme::Identity)).unwrap();
        let sum: u32 = result.unwrap().groups.iter().map(|group| group.quanta).sum();
        assert_eq!(sum, 4);
    }

    #[test]
    fn several_acids_of_different_groups_give_no_state() {
        let mut profile = lupin();
        profile.push(ProfileEntry {
            fatty_acids: vec![FattyAcid::new(16, &[]), FattyAcid::new(16, &[9])],
            value: Some(0.5),
        });
        let result = convolve_profile(&profile, &configuration(Axis::UnsaturatedBonds, WindowScheme::Identity)).unwrap();
        assert_eq!(result, None);
    }

    #[test]
    fn undefined_acids_do_not_change_the_label_on_chain_length_axis() {
        let mut profile = lupin();
        profile.push(ProfileEntry {
            fatty_acids: Vec::new(),
            value: Some(5.0),
        });
        let expected = convolve_profile(&lupin(), &configuration(Axis::ChainLength, WindowScheme::Identity)).unwrap();
        let result = convolve_profile(&profile, &configuration(Axis::ChainLength, WindowScheme::Identity)).unwrap();
        assert_eq!(result, expected);
    }

    #[test]
    fn only_undefined_acids_give_no_state() {
        let profile = vec![ProfileEntry {
            fatty_acids: Vec::new(),
            value: Some(5.0),
        }];
        let result = convolve_profile(&profile, &configuration(Axis::ChainLength, WindowScheme::Identity)).unwrap();
        assert_eq!(result, None);
    }

    #[test]
    fn entry_without_acids_and_value_is_skipped() {
        let mut profile = lupin();
        profile.push(ProfileEntry {
            fatty_acids: Vec::new(),
            value: None,
        });
        let expected = convolve_profile(&lupin(), &configuration(Axis::ChainLength, WindowScheme::Identity)).unwrap();
        let result = convolve_profile(&profile, &configuration(Axis::ChainLength, WindowScheme::Identity)).unwrap();
        assert_eq!(result, expected);
    }
}

//! Свёртка одного профиля: проекция на ось, объединение, квантование
//! (спецификация свёртки, разделы 2–4).

use std::collections::BTreeMap;

use anyhow::Result;
use serde::Serialize;

use crate::axis::{AxisConfiguration, Group};
use crate::fatty_acid::FattyAcid;
use crate::quantization::quantize;

/// Строка профиля: кислота и её значение. `None` — значение не указано,
/// кислота в расчёте не участвует.
#[derive(Debug)]
pub struct ProfileEntry {
    pub fatty_acid: FattyAcid,
    pub value: Option<f64>,
}

/// Содержимое новой колонки: группа, в которую попала кислота, и число
/// квантов этой группы. Весь профиль восстанавливается по различным группам.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct QuantaGroup {
    pub group: Group,
    pub quanta: u32,
    pub quanta_count: u32,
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

/// Результат по строкам профиля, в том же порядке. `None` — у строки нет
/// группы: значение не указано, кислота не участвует в оси или у профиля
/// нет состояния на этой оси.
pub fn convolve_profile(
    entries: &[ProfileEntry],
    configuration: &ConvolutionConfiguration,
) -> Result<Vec<Option<QuantaGroup>>> {
    let no_state = vec![None; entries.len()];

    let mut groups: Vec<Option<Group>> = Vec::with_capacity(entries.len());
    let mut total = 0.0;
    let mut axis_total = 0.0;
    for entry in entries {
        let group = match entry.value {
            Some(_) => configuration.axis_configuration.group_of(&entry.fatty_acid)?,
            None => None,
        };
        if let Some(value) = entry.value {
            total += value;
            if group.is_some() {
                axis_total += value;
            }
        }
        groups.push(group);
    }

    if total <= 0.0 {
        return Ok(no_state);
    }
    if configuration.axis_configuration.axis.is_position()
        && axis_total / total * 100.0 < configuration.minimum_unsaturated_share
    {
        return Ok(no_state);
    }

    // доли категорий (нормировка на сумму по оси делается при квантовании)
    let mut values: BTreeMap<Group, f64> = BTreeMap::new();
    for (entry, group) in entries.iter().zip(groups.iter().copied()) {
        if let (Some(value), Some(group)) = (entry.value, group) {
            *values.entry(group).or_insert(0.0) += value;
        }
    }
    let quanta = quantize(&values, configuration.quanta_count);

    Ok(groups
        .into_iter()
        .map(|group| {
            group.map(|group| QuantaGroup {
                group,
                quanta: quanta[&group],
                quanta_count: configuration.quanta_count,
            })
        })
        .collect())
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
                fatty_acid: FattyAcid::new(chain_length, &positions),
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

    fn quanta_group(group: Group, quanta: u32) -> Option<QuantaGroup> {
        Some(QuantaGroup { group, quanta, quanta_count: 4 })
    }

    #[test]
    fn lupin_unsaturation_classes() {
        let result = convolve_profile(&lupin(), &configuration(Axis::UnsaturatedBonds, WindowScheme::Classes)).unwrap();
        let saturated = Group::UnsaturationClass(UnsaturationClass::Saturated);
        let mono = Group::UnsaturationClass(UnsaturationClass::Monounsaturated);
        let poly = Group::UnsaturationClass(UnsaturationClass::Polyunsaturated);
        // SFA 19,3 %, MUFA 44,2 %, PUFA 36,6 % → 1 / 2 / 1
        assert_eq!(result[0], quanta_group(saturated, 1));
        assert_eq!(result[1], quanta_group(mono, 2));
        assert_eq!(result[3], quanta_group(mono, 2));
        assert_eq!(result[4], quanta_group(poly, 1));
        assert_eq!(result[8], quanta_group(saturated, 1));
    }

    #[test]
    fn lupin_chain_length_classes() {
        let result = convolve_profile(&lupin(), &configuration(Axis::ChainLength, WindowScheme::Classes)).unwrap();
        let long = Group::ChainLengthClass(ChainLengthClass::Long);
        let very_long = Group::ChainLengthClass(ChainLengthClass::VeryLong);
        assert_eq!(result[0], quanta_group(long, 4));
        assert_eq!(result[7], quanta_group(very_long, 0));
    }

    #[test]
    fn lupin_omega_positions() {
        let result = convolve_profile(&lupin(), &configuration(Axis::OmegaPosition, WindowScheme::Identity)).unwrap();
        // ω-3 3,5 %, ω-6 41,8 %, ω-7 0,5 %, ω-9 54,2 % → 0 / 2 / 0 / 2
        assert_eq!(result[0], None); // насыщенная кислота не участвует
        assert_eq!(result[1], quanta_group(Group::OmegaPosition(7), 0));
        assert_eq!(result[3], quanta_group(Group::OmegaPosition(9), 2));
        assert_eq!(result[4], quanta_group(Group::OmegaPosition(6), 2));
        assert_eq!(result[5], quanta_group(Group::OmegaPosition(3), 0));
    }

    #[test]
    fn quanta_sum_to_quanta_count() {
        for axis in [Axis::ChainLength, Axis::UnsaturatedBonds, Axis::OmegaPosition, Axis::DeltaPosition] {
            let result = convolve_profile(&lupin(), &configuration(axis, WindowScheme::Identity)).unwrap();
            let mut groups: BTreeMap<Group, u32> = BTreeMap::new();
            for quanta_group in result.into_iter().flatten() {
                groups.insert(quanta_group.group, quanta_group.quanta);
            }
            assert_eq!(groups.values().sum::<u32>(), 4);
        }
    }

    #[test]
    fn missing_value_gets_no_group() {
        let mut profile = lupin();
        profile[6].value = None;
        let result = convolve_profile(&profile, &configuration(Axis::ChainLength, WindowScheme::Identity)).unwrap();
        assert_eq!(result[6], None);
        assert!(result[0].is_some());
    }

    #[test]
    fn almost_saturated_profile_has_no_position_state() {
        let profile = entries(vec![
            (16, vec![], Some(60.0)),
            (18, vec![], Some(35.0)),
            (18, vec![9], Some(5.0)),
        ]);
        let result = convolve_profile(&profile, &configuration(Axis::OmegaPosition, WindowScheme::Identity)).unwrap();
        assert!(result.iter().all(Option::is_none));
    }

    #[test]
    fn empty_profile_has_no_state() {
        let profile = entries(vec![(16, vec![], Some(0.0))]);
        let result = convolve_profile(&profile, &configuration(Axis::ChainLength, WindowScheme::Identity)).unwrap();
        assert_eq!(result, vec![None]);
    }
}

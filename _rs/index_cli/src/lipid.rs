//! Правила и разбор значений колонки `Lipid`.
//!
//! Значения колонки — RON enum variants: `Total`, `Neutral` или
//! `Triacylglycerol([1,2,3])`. Весь текст ячейки разбирается одним RON-парсером.

use serde::{
    de::{EnumAccess, VariantAccess, Visitor},
    Deserialize, Deserializer, Serialize,
};
use std::fmt;

use crate::ron_identifier::Identifier;

pub const TOTAL: &str = "Total";
pub const NEUTRAL: &str = "Neutral";
pub const PHOSPHO: &str = "Phospho";
pub const TRIACYLGLYCEROL: &str = "Triacylglycerol";

/// Порядок разделов в Markdown-индексах. Остальные липиды идут после них по алфавиту.
pub const MD_INDEX_ORDER: [&str; 4] = [TOTAL, NEUTRAL, PHOSPHO, TRIACYLGLYCEROL];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    pub name: String,
    pub stereospecific_numbers: Option<Vec<u8>>,
}

impl Parsed {
    /// Каноническое значение поля `Lipid`, сериализованное как RON enum.
    pub fn render(&self) -> String {
        match &self.stereospecific_numbers {
            Some(numbers) => render_triacylglycerol(numbers),
            // Unit variants serialize to their bare RON identifier.
            None => self.name.clone(),
        }
    }
}

impl<'de> Deserialize<'de> for Parsed {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_enum("Lipid", &[], LipidVisitor)
    }
}

struct LipidVisitor;

impl<'de> Visitor<'de> for LipidVisitor {
    type Value = Parsed;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a RON Lipid enum variant")
    }

    fn visit_enum<A>(self, data: A) -> Result<Self::Value, A::Error>
    where
        A: EnumAccess<'de>,
    {
        let (name, variant) = data.variant::<Identifier>()?;
        let name = name.0;
        let stereospecific_numbers = if name == TRIACYLGLYCEROL {
            let numbers = variant.newtype_variant::<Vec<u8>>()?;
            if !is_valid_stereospecific_numbers(&numbers) {
                return Err(<A::Error as serde::de::Error>::custom(concat!(
                    "stereospecific numbers must be a non-empty non-decreasing sequence of 1, 2, 3 ",
                    "(repetitions are allowed)"
                )));
            }
            Some(numbers)
        } else {
            // RON проверит отсутствие payload после десериализации unit-варианта.
            variant.unit_variant()?;
            None
        };

        Ok(Parsed {
            name,
            stereospecific_numbers,
        })
    }
}

#[derive(Serialize)]
enum LipidOutput {
    Triacylglycerol(Vec<u8>),
}

/// Сериализует `Triacylglycerol` как полное RON enum-значение.
pub fn render_triacylglycerol(numbers: &[u8]) -> String {
    ron::to_string(&LipidOutput::Triacylglycerol(numbers.to_vec()))
        .expect("serializing a triacylglycerol to RON cannot fail")
}

/// Разбирает всю ячейку `Lipid` как RON enum. Стереоспецифические номера
/// допустимы только у варианта `Triacylglycerol` и обязательны для него.
pub fn parse(value: &str) -> Result<Parsed, String> {
    ron::from_str(value).map_err(|error| {
        if value.trim() == TRIACYLGLYCEROL {
            format!(
                "`{TRIACYLGLYCEROL}` must include stereospecific numbers, e.g. `{TRIACYLGLYCEROL}([1,2,3])`"
            )
        } else {
            error.to_string()
        }
    })
}

/// Проверяет непустую неубывающую последовательность позиций 1, 2, 3.
/// Повторы разрешены: каждый элемент массива считается отдельной позицией.
pub fn is_valid_stereospecific_numbers(numbers: &[u8]) -> bool {
    !numbers.is_empty()
        && numbers.iter().all(|number| (1..=3).contains(number))
        && numbers.windows(2).all(|pair| pair[0] <= pair[1])
}

/// Место раздела в Markdown-индексах: известные липиды по порядку, остальные в конце.
pub fn md_index_position(lipid: &str) -> usize {
    MD_INDEX_ORDER
        .iter()
        .position(|known| *known == lipid)
        .unwrap_or(MD_INDEX_ORDER.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_ron_enum_variants() {
        let parsed = parse("Triacylglycerol([1,2,3])").unwrap();
        assert_eq!(parsed.name, TRIACYLGLYCEROL);
        assert_eq!(parsed.stereospecific_numbers, Some(vec![1, 2, 3]));
        assert_eq!(parsed.render(), "Triacylglycerol([1,2,3])");

        let repeated = parse("Triacylglycerol([1,2,2,3])").unwrap();
        assert_eq!(repeated.stereospecific_numbers, Some(vec![1, 2, 2, 3]));
        assert_eq!(repeated.render(), "Triacylglycerol([1,2,2,3])");

        let neutral = parse("Neutral").unwrap();
        assert_eq!(neutral.name, NEUTRAL);
        assert_eq!(neutral.stereospecific_numbers, None);
        assert_eq!(neutral.render(), "Neutral");
    }

    #[test]
    fn ron_parser_handles_whitespace_and_rejects_malformed_values() {
        let parsed = parse("Triacylglycerol ( [1, 2, 3] )").unwrap();
        assert_eq!(parsed.render(), "Triacylglycerol([1,2,3])");

        assert!(parse("Total([1,2,3])").is_err());
        assert!(parse("Triacylglycerol").is_err());
        assert!(parse("Triacylglycerol([1,2,3]").is_err());
    }

    #[test]
    fn validates_stereospecific_number_sets() {
        assert!(is_valid_stereospecific_numbers(&[1, 2, 3]));
        assert!(is_valid_stereospecific_numbers(&[1, 3]));
        assert!(is_valid_stereospecific_numbers(&[2]));
        assert!(!is_valid_stereospecific_numbers(&[3, 1]));
        assert!(!is_valid_stereospecific_numbers(&[1, 3, 2]));
        assert!(is_valid_stereospecific_numbers(&[1, 1]));
        assert!(is_valid_stereospecific_numbers(&[1, 2, 2, 3]));
        assert!(is_valid_stereospecific_numbers(&[1, 1, 1, 1, 1]));
        assert!(!is_valid_stereospecific_numbers(&[4]));
        assert!(!is_valid_stereospecific_numbers(&[]));
    }

    #[test]
    fn unknown_ron_unit_variants_are_preserved() {
        let parsed = parse("UnknownLipid").unwrap();
        assert_eq!(parsed.name, "UnknownLipid");
        assert_eq!(parsed.render(), "UnknownLipid");

        assert!(parse("Unknown lipid type").is_err());
        assert!(parse("Triacylglycerol").is_err());
    }
}

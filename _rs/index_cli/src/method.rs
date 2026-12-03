//! Разбор значений колонки `Method` как RON enum variants.
//!
//! Поддерживаются простые варианты (`Experimental`) и параметризованные
//! (`Calculated(External)`). Внутренний вариант `Calculated` остаётся открытым:
//! проверка допускает любой его непустой RON unit variant.

use serde::{
    de::{EnumAccess, VariantAccess, Visitor},
    Deserialize, Deserializer, Serialize,
};
use std::fmt;

use crate::ron_identifier::Identifier;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    pub name: String,
    pub argument: Option<String>,
}

impl Parsed {
    pub fn is_calculated(&self) -> bool {
        self.name == "Calculated" && self.argument.is_some()
    }

    pub fn is_experimental(&self) -> bool {
        self.name == "Experimental" && self.argument.is_none()
    }

    pub fn is_calculated_internal(&self) -> bool {
        self.name == "Calculated" && self.argument.as_deref() == Some("Internal")
    }

    pub fn is_calculated_external(&self) -> bool {
        self.name == "Calculated" && self.argument.as_deref() == Some("External")
    }
}

impl<'de> Deserialize<'de> for Parsed {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_enum("Method", &[], MethodVisitor)
    }
}

struct MethodVisitor;

impl<'de> Visitor<'de> for MethodVisitor {
    type Value = Parsed;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a RON Method enum variant")
    }

    fn visit_enum<A>(self, data: A) -> Result<Self::Value, A::Error>
    where
        A: EnumAccess<'de>,
    {
        let (name, variant) = data.variant::<Identifier>()?;
        let name = name.0;
        let argument = if name == "Calculated" {
            Some(variant.newtype_variant::<VariantName>()?.0)
        } else {
            variant.unit_variant()?;
            None
        };
        Ok(Parsed { name, argument })
    }
}

#[derive(Debug)]
struct VariantName(String);

impl<'de> Deserialize<'de> for VariantName {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_enum("CalculatedKind", &[], VariantNameVisitor)
    }
}

struct VariantNameVisitor;

impl<'de> Visitor<'de> for VariantNameVisitor {
    type Value = VariantName;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a RON unit enum variant")
    }

    fn visit_enum<A>(self, data: A) -> Result<Self::Value, A::Error>
    where
        A: EnumAccess<'de>,
    {
        let (name, variant) = data.variant::<Identifier>()?;
        variant.unit_variant()?;
        Ok(VariantName(name.0))
    }
}

#[derive(Serialize)]
enum MethodOutput {
    Experimental,
    Calculated(CalculatedKindOutput),
}

#[derive(Serialize)]
enum CalculatedKindOutput {
    External,
}

pub fn experimental() -> String {
    ron::to_string(&MethodOutput::Experimental)
        .expect("serializing Experimental to RON cannot fail")
}

pub fn calculated_external() -> String {
    ron::to_string(&MethodOutput::Calculated(CalculatedKindOutput::External))
        .expect("serializing Calculated(External) to RON cannot fail")
}

pub fn parse(value: &str) -> Result<Parsed, String> {
    ron::from_str(value).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_method_variants_as_ron() {
        assert_eq!(experimental(), "Experimental");
        assert_eq!(calculated_external(), "Calculated(External)");
        assert!(parse("Experimental").unwrap().is_experimental());
        assert!(parse("Calculated(External)").unwrap().is_calculated_external());
        assert!(parse("Calculated(Internal)").unwrap().is_calculated_internal());
        assert!(parse("Calculated(Custom)").unwrap().is_calculated());
        assert!(!parse("Measured").unwrap().is_calculated());
    }

    #[test]
    fn handles_ron_whitespace() {
        let parsed = parse("Calculated ( External )").unwrap();
        assert!(parsed.is_calculated_external());
    }

    #[test]
    fn rejects_non_ron_and_wrong_variant_shapes() {
        assert!(parse("Calculated(").is_err());
        assert!(parse("Calculated(External, Internal)").is_err());
        assert!(parse("Measured(External)").is_err());
        assert!(parse("\"Calculated(External)\"").is_err());
    }
}

//! Разбор и сериализация общего идентификатора из колонки `ID`.
//!
//! `internal` и `doi` независимы: допустимы только внутренний ID, только DOI
//! или оба значения. Внутренний ID состоит из названия источника и его
//! числового номера. Отсутствующие `None` пропускаются, а `Some` записывается
//! без обёртки благодаря расширению RON `IMPLICIT_SOME`.

use serde::{Deserialize, Serialize};

fn ron_options() -> ron::Options {
    ron::Options::default()
        .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME)
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Internal {
    pub name: String,
    pub index: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parsed {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internal: Option<Internal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doi: Option<String>,
}

/// Старые enum-варианты оставлены для распознавания. Старый `Internal(String)`
/// нельзя автоматически преобразовать: в нём нет отдельного числового индекса.
#[derive(Debug, Deserialize)]
enum LegacyWireId {
    Internal(String),
    Doi(String),
}

impl Parsed {
    /// Каноническое значение ячейки CSV.
    /// `None` пропускается, а `Some(value)` сериализуется без `Some(...)`.
    pub fn render(&self) -> String {
        ron_options()
            .to_string(self)
            .expect("serializing an ID to RON cannot fail")
    }
}

pub fn internal(name: impl Into<String>, index: u64) -> Parsed {
    Parsed {
        internal: Some(Internal {
            name: name.into(),
            index,
        }),
        doi: None,
    }
}

pub fn doi(value: impl Into<String>) -> Parsed {
    Parsed {
        internal: None,
        doi: Some(value.into()),
    }
}

pub fn both(name: impl Into<String>, index: u64, doi: impl Into<String>) -> Parsed {
    Parsed {
        internal: Some(Internal {
            name: name.into(),
            index,
        }),
        doi: Some(doi.into()),
    }
}

/// Все уникальные числовые внутренние ID, предназначенные для имени файла.
pub fn file_indices<'a>(
    identifiers: impl IntoIterator<Item = &'a Parsed>,
) -> std::collections::BTreeSet<u64> {
    identifiers
        .into_iter()
        .filter_map(|identifier| identifier.internal.as_ref().map(|internal| internal.index))
        .collect()
}

/// Разбирает структуру RON. Отсутствующие поля трактуются как `None`,
/// а обычное значение в поле `Option` — как `Some` благодаря `IMPLICIT_SOME`.
pub fn parse(value: &str) -> Result<Parsed, String> {
    let options = ron_options();
    match options.from_str::<Parsed>(value) {
        Ok(parsed) => {
            if parsed.internal.is_none() && parsed.doi.is_none() {
                return Err("identifier must contain `internal` or `doi`".to_owned());
            }
            Ok(parsed)
        }
        Err(struct_error) => {
            match options.from_str::<LegacyWireId>(value) {
                Ok(LegacyWireId::Doi(value)) => Ok(doi(value)),
                Ok(LegacyWireId::Internal(value)) => Err(format!(
                    "legacy `Internal({value:?})` has no numeric `index`; use `internal:(name:\"...\",index:...)`"
                )),
                Err(legacy_error) => Err(format!(
                    "{struct_error}; legacy enum format: {legacy_error}"
                )),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_and_deserializes_internal_and_doi_independently() {
        let both = both("Хроматэк - Кристалл 5000.2", 1658, "10.1234/abc");
        let rendered = both.render();
        assert_eq!(parse(&rendered).unwrap(), both);
        assert_eq!(
            rendered,
            r#"(internal:(name:"Хроматэк - Кристалл 5000.2",index:1658),doi:"10.1234/abc")"#
        );
        assert!(!rendered.contains("Some("));

        let internal_only = internal("Хроматэк - Кристалл 5000.2", 1658);
        let rendered = internal_only.render();
        assert_eq!(parse(&rendered).unwrap(), internal_only);
        assert_eq!(
            rendered,
            r#"(internal:(name:"Хроматэк - Кристалл 5000.2",index:1658))"#
        );
        assert!(!rendered.contains("doi:"));

        let doi_only = doi("10.1234/abc");
        let rendered = doi_only.render();
        assert_eq!(parse(&rendered).unwrap(), doi_only);
        assert_eq!(rendered, r#"(doi:"10.1234/abc")"#);
        assert!(!rendered.contains("internal:"));
    }

    #[test]
    fn deserializes_when_none_fields_are_omitted() {
        assert_eq!(
            parse(r#"(internal:(name:"Lab",index:1658),doi:"10.1234/abc")"#).unwrap(),
            both("Lab", 1658, "10.1234/abc")
        );
        assert_eq!(
            parse(r#"(internal:(name:"Lab",index:1658))"#).unwrap(),
            internal("Lab", 1658)
        );
        assert_eq!(parse(r#"(doi:"10.1234/abc")"#).unwrap(), doi("10.1234/abc"));
    }

    #[test]
    fn explicit_none_is_normalized_to_an_omitted_field() {
        let parsed = parse(r#"(internal: None, doi: "10.1234/abc")"#).unwrap();
        assert_eq!(parsed.render(), r#"(doi:"10.1234/abc")"#);
    }

    #[test]
    fn accepts_explicit_some_for_backward_compatibility() {
        assert_eq!(
            parse(r#"(internal: Some((name:"Lab",index:1658)), doi: Some("10.1234/abc"))"#)
                .unwrap(),
            both("Lab", 1658, "10.1234/abc")
        );
    }

    #[test]
    fn accepts_the_legacy_doi_enum_but_rejects_underspecified_internal_enum() {
        assert_eq!(parse(r#"Doi("10.1234/abc")"#).unwrap(), doi("10.1234/abc"));
        let error = parse(r#"Internal("Crisrall 12345")"#).unwrap_err();
        assert!(error.contains("has no numeric `index`"));
    }

    #[test]
    fn collects_and_deduplicates_filename_ids() {
        let ids = [
            internal("Lab A", 2),
            internal("Lab A", 1),
            internal("Lab B", 2),
            doi("10.1234/abc"),
        ];
        let expected: std::collections::BTreeSet<u64> = [1, 2].into_iter().collect();
        assert_eq!(file_indices(ids.iter()), expected);
    }

    #[test]
    fn rejects_empty_identifier_struct_and_unknown_variants() {
        assert!(parse("()").is_err());
        assert!(parse("not RON").is_err());
        assert!(parse(r#"Other("x")"#).is_err());
    }
}

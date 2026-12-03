//! Имена файлов вида `{Lipid=Total}{Id=980}{Id=981}{Index=1}{Name=H-150}.csv`.
//!
//! В `Id` перечисляются все уникальные `internal.index` из строк файла.
//! DOI в имени файла не дублируется: он уже общий для каталога и содержится в ID.

use std::collections::BTreeSet;

/// Символы, которые нельзя использовать в именах файлов (самые строгие правила —
/// у Windows), а также скобки, из которых состоит само имя.
const FORBIDDEN: &[char] = &['/', '\\', ':', '*', '?', '"', '<', '>', '|', '{', '}'];

/// Каноническое имя файла. Внутренние ID вставляются в возрастающем порядке.
pub fn render(
    lipid: &str,
    internal_ids: &BTreeSet<u64>,
    index: &str,
    name: &str,
) -> Result<String, String> {
    for value in [lipid, index, name] {
        if let Some(character) = value
            .chars()
            .find(|character| FORBIDDEN.contains(character) || character.is_control())
        {
            return Err(format!(
                "value `{value}` contains `{}`, which cannot be used in a file name",
                character.escape_default()
            ));
        }
    }
    let id_parts = internal_ids
        .iter()
        .map(|id| format!("{{Id={id}}}"))
        .collect::<String>();
    Ok(format!("{{Lipid={lipid}}}{id_parts}{{Index={index}}}{{Name={name}}}.csv"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_name_without_internal_ids() {
        assert_eq!(
            render("Total", &BTreeSet::new(), "1", "RHA-274").unwrap(),
            "{Lipid=Total}{Index=1}{Name=RHA-274}.csv"
        );
    }

    #[test]
    fn canonical_name_includes_one_internal_id() {
        assert_eq!(
            render("Total", &[980].into_iter().collect(), "1", "H-150").unwrap(),
            "{Lipid=Total}{Id=980}{Index=1}{Name=H-150}.csv"
        );
    }

    #[test]
    fn multiple_internal_ids_are_written_as_repeated_segments_in_numeric_order() {
        let ids = [3, 1, 2, 2].into_iter().collect();
        assert_eq!(
            render("Total", &ids, "1", "H-150").unwrap(),
            "{Lipid=Total}{Id=1}{Id=2}{Id=3}{Index=1}{Name=H-150}.csv"
        );
    }

    #[test]
    fn forbidden_characters_are_reported() {
        assert!(render("Total", &BTreeSet::new(), "1", "a/b").is_err());
        assert!(render("Total", &BTreeSet::new(), "1", "a}b").is_err());
    }
}

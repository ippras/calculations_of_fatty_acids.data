//! Проверки каталога.
//!
//! * DOI в пределах папки имеет одно значение; внутренние ID (источник + номер) могут различаться;
//! * уникальность повторности определяется по `Lipid + DOI + Index`, а при отсутствии
//!   DOI — по `Lipid + internal.name + internal.index + Index`; разные типы `Lipid` — разные анализы;
//! * последовательность `Index` проверяется отдельно для каждой серии идентификатора
//!   внутри каждого типа `Lipid`;
//! * имя папки заканчивается годом из `Year`;
//! * лишние файлы рядом с csv (`TEMP.md`, `README.m`) — предупреждение.

use crate::{catalog::FileEntry, check::Summary, id, problem::Problem, text::quote_list};
use std::collections::{BTreeMap, BTreeSet};

const MAXIMUM_CHECKED_INDEX: u64 = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum SeriesKey<'a> {
    Doi(&'a str),
    Internal(&'a str, u64),
}

impl SeriesKey<'_> {
    fn render(self) -> String {
        match self {
            Self::Doi(value) => format!("doi: {value}"),
            Self::Internal(name, index) => format!("internal: {name}#{index}"),
        }
    }
}

fn series_key(identifier: &id::Parsed) -> Option<SeriesKey<'_>> {
    identifier
        .doi
        .as_deref()
        .map(SeriesKey::Doi)
        .or_else(|| {
            identifier
                .internal
                .as_ref()
                .map(|internal| SeriesKey::Internal(&internal.name, internal.index))
        })
}

/// DOI каталога для ссылки в README.md: возвращается, если у всех строк во всех
/// файлах указан один и тот же DOI. Наличие дополнительных внутренних ID не мешает.
pub fn common_doi(summaries: &[Summary]) -> Option<&str> {
    let mut common: Option<&str> = None;
    for summary in summaries {
        if summary.ids.is_empty() {
            return None;
        }
        for identifier in &summary.ids {
            let doi = identifier.doi.as_deref()?;
            match common {
                None => common = Some(doi),
                Some(value) if value == doi => {}
                Some(_) => return None,
            }
        }
    }
    common
}

/// `label` — как называть папку в сообщениях, `name` — имя папки.
pub fn check_directory(
    label: &str,
    name: &str,
    summaries: &[Summary],
    other_files: &[FileEntry],
) -> Vec<Problem> {
    let mut problems = Vec::new();

    // DOI может присутствовать в нескольких файлах каталога, но его значение
    // должно быть общим. Внутренние значения не участвуют в этой проверке.
    let mut doi_files: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for summary in summaries {
        for identifier in &summary.ids {
            if let Some(doi) = identifier.doi.as_deref() {
                doi_files.entry(doi).or_default().insert(summary.relative.as_str());
            }
        }
    }
    let mut common_doi: Option<(&str, usize)> = None;
    for (doi, files) in &doi_files {
        if common_doi.map_or(true, |(_, count)| files.len() > count) {
            common_doi = Some((*doi, files.len()));
        }
    }
    if let Some((expected, _)) = common_doi {
        for (doi, files) in &doi_files {
            if *doi != expected {
                for relative in files {
                    problems.push(Problem::error(
                        *relative,
                        format!(
                            "`ID.doi` value `{doi}` differs from `{expected}` used by most files of the directory"
                        ),
                    ));
                }
            }
        }
    }

    // DOI идентифицирует серию повторностей независимо от внутренних ID.
    // Без DOI серия определяется внутренним ID. Разные типы Lipid — разные
    // анализы одного биологического образца, поэтому Lipid входит в ключ.
    let mut owners: BTreeMap<(&str, SeriesKey<'_>, &str), &str> = BTreeMap::new();
    for summary in summaries {
        for identifier in &summary.ids {
            let Some(series) = series_key(identifier) else { continue };
            let key = (summary.lipid.as_str(), series, summary.index.as_str());
            if let Some(previous) = owners.insert(key, summary.relative.as_str()) {
                if previous != summary.relative.as_str() {
                    problems.push(Problem::error(
                        &summary.relative,
                        format!(
                            "the combination `Lipid` + `ID` + `Index` (`{}` + `{}` + `{}`) is already used by {previous}",
                            summary.lipid,
                            series.render(),
                            summary.index
                        ),
                    ));
                }
            }
        }
    }

    // Индекс повторности должен идти подряд отдельно для каждой серии ID
    // внутри соответствующего типа анализа (Lipid).
    let mut indices: BTreeMap<(&str, SeriesKey<'_>), BTreeSet<u64>> = BTreeMap::new();
    for summary in summaries {
        let Some(parts) = crate::index::segments(&summary.index) else {
            continue;
        };
        if parts.len() == 1 {
            if let Ok(number) = parts[0].parse::<u64>() {
                for identifier in &summary.ids {
                    if let Some(series) = series_key(identifier) {
                        indices
                            .entry((summary.lipid.as_str(), series))
                            .or_default()
                            .insert(number);
                    }
                }
            }
        }
    }
    for ((lipid_name, identifier), numbers) in &indices {
        let Some(&largest) = numbers.last() else {
            continue;
        };
        if largest > MAXIMUM_CHECKED_INDEX {
            continue;
        }
        let missing: Vec<String> = (1..=largest)
            .filter(|number| !numbers.contains(number))
            .map(|number| number.to_string())
            .collect();
        if !missing.is_empty() {
            problems.push(Problem::warning(
                label,
                format!(
                    "`Index` values for `Lipid` `{lipid_name}` and `{}` are not 1..={largest} without gaps: missing {}",
                    identifier.render(),
                    quote_list(missing.iter().map(String::as_str))
                ),
            ));
        }
    }

    // Одинаковые ID + Index допустимы для разных типов Lipid: это разные анализы.

    let characters: Vec<char> = name.chars().collect();
    if characters.len() >= 4 {
        let year: String = characters[characters.len() - 4..].iter().collect();
        if year.bytes().all(|byte| byte.is_ascii_digit()) {
            let other_years: BTreeSet<&str> = summaries
                .iter()
                .map(|summary| summary.year.as_str())
                .filter(|date_year| *date_year != year.as_str())
                .collect();
            if !other_years.is_empty() {
                problems.push(Problem::warning(
                    label,
                    format!(
                        "the directory name ends with {year}, but `Year` has the value {}",
                        quote_list(other_years.iter().copied())
                    ),
                ));
            }
        }
    }

    for file in other_files {
        let hint = if file.file_name.to_lowercase().starts_with("index") {
            " (a misspelled README.md?)"
        } else {
            ""
        };
        problems.push(Problem::warning(
            &file.relative,
            format!("unexpected file next to csv files{hint}"),
        ));
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn summary(lipid: &str, index: &str, name: &str, doi: &str) -> Summary {
        Summary {
            relative: format!("D/{{Lipid={lipid}}}{{Index={index}}}{{Name={name}}}.csv"),
            file_name: format!("{{Lipid={lipid}}}{{Index={index}}}{{Name={name}}}.csv"),
            ids: vec![id::doi(doi)],
            index: index.to_owned(),
            year: "1997".to_owned(),
            month: "08".to_owned(),
            day: "01".to_owned(),
            genus: r#"["Helianthus"]"#.to_owned(),
            species: r#"["Helianthus annuus"]"#.to_owned(),
            name: name.to_owned(),
            lipid: lipid.to_owned(),
        }
    }

    fn errors(problems: &[Problem]) -> Vec<&str> {
        problems
            .iter()
            .filter(|problem| problem.severity == crate::problem::Severity::Error)
            .map(|problem| problem.message.as_str())
            .collect()
    }

    #[test]
    fn distinct_id_index_pairs_are_fine() {
        let summaries = [
            summary("Total", "1", "A", "10.1/x"),
            summary("Total", "2", "B", "10.1/x"),
            summary("Triacylglycerol", "3", "C", "10.1/x"),
        ];
        assert!(check_directory("D", "Name1997", &summaries, &[]).is_empty());
    }

    #[test]
    fn different_doi_values_in_a_directory_are_an_error_on_the_minority_file() {
        let summaries = [
            summary("Total", "1", "A", "10.1/x"),
            summary("Total", "2", "B", "10.1/x"),
            summary("Total", "3", "C", "10.1/y"),
        ];
        let problems = check_directory("D", "Name1997", &summaries, &[]);
        assert_eq!(errors(&problems).len(), 1);
        assert!(errors(&problems)[0].contains("differs from `10.1/x`"));
    }

    #[test]
    fn internal_only_files_do_not_require_one_shared_id() {
        let mut first = summary("Total", "1", "A", "10.1/x");
        let mut second = summary("Total", "1", "B", "10.1/x");
        first.ids = vec![id::internal("Lab", 1)];
        second.ids = vec![id::internal("Lab", 2)];
        assert!(check_directory("D", "Name1997", &[first, second], &[]).is_empty());
    }

    #[test]
    fn same_doi_and_index_are_allowed_for_different_lipids() {
        let summaries = [
            summary("Total", "1", "A", "10.1/x"),
            summary("Triacylglycerol", "1", "A", "10.1/x"),
        ];
        assert!(check_directory("D", "Name1997", &summaries, &[]).is_empty());
    }

    #[test]
    fn same_doi_and_index_are_rejected_for_the_same_lipid() {
        let summaries = [
            summary("Total", "1", "A", "10.1/x"),
            summary("Total", "1", "B", "10.1/x"),
        ];
        let problems = check_directory("D", "Name1997", &summaries, &[]);
        assert_eq!(errors(&problems).len(), 1);
        assert!(errors(&problems)[0].contains("`Lipid` + `ID` + `Index`"));
    }

    #[test]
    fn same_internal_id_and_index_are_allowed_for_different_lipids() {
        let mut total = summary("Total", "1", "A", "10.1/x");
        let mut triacylglycerol = summary("Triacylglycerol", "1", "A", "10.1/x");
        total.ids = vec![id::internal("Lab", 1)];
        triacylglycerol.ids = vec![id::internal("Lab", 1)];
        assert!(check_directory("D", "Name1997", &[total, triacylglycerol], &[]).is_empty());
    }

    #[test]
    fn internal_id_and_index_pair_must_be_unique_when_no_doi_is_available() {
        let mut first = summary("Total", "1", "A", "10.1/x");
        let mut second = summary("Total", "1", "B", "10.1/x");
        first.ids = vec![id::internal("Lab", 1)];
        second.ids = vec![id::internal("Lab", 1)];
        let problems = check_directory("D", "Name1997", &[first, second], &[]);
        assert_eq!(errors(&problems).len(), 1);
        assert!(errors(&problems)[0].contains("`Lipid` + `ID` + `Index`"));
    }

    #[test]
    fn internal_identifiers_can_differ_within_one_file_without_doi() {
        let mut one_file = summary("Total", "1", "A", "10.1/x");
        one_file.ids = vec![id::internal("Lab", 1), id::internal("Lab", 2)];
        assert!(check_directory("D", "Name1997", &[one_file], &[]).is_empty());
    }

    #[test]
    fn same_doi_and_index_for_same_lipid_conflict_even_with_different_internal_ids() {
        let first = Summary {
            ids: vec![id::both("Lab", 1, "10.1/x")],
            ..summary("Total", "1", "A", "10.1/x")
        };
        let second = Summary {
            ids: vec![id::both("Lab", 2, "10.1/x")],
            ..summary("Total", "1", "B", "10.1/x")
        };
        let problems = check_directory("D", "Name1997", &[first, second], &[]);
        assert_eq!(errors(&problems).len(), 1);
        assert!(errors(&problems)[0].contains("`Lipid` + `ID` + `Index`"));
    }

    #[test]
    fn equal_indices_for_different_ids_are_independent() {
        let mut first = summary("Total", "1", "A", "10.1/x");
        let mut second = summary("Total", "1", "B", "10.1/x");
        first.ids = vec![id::internal("Lab", 1)];
        second.ids = vec![id::internal("Lab", 2)];
        second.genus = r#"["Zea"]"#.to_owned();
        second.species = r#"["Zea mays"]"#.to_owned();
        assert!(check_directory("D", "Name1997", &[first, second], &[]).is_empty());
    }

    #[test]
    fn gaps_in_indices_are_warned_about_per_identifier_and_lipid() {
        let summaries = [
            summary("Triacylglycerol", "5", "A", "10.1/x"),
            summary("Triacylglycerol", "6", "B", "10.1/x"),
        ];
        let problems = check_directory("D", "Name1997", &summaries, &[]);
        assert_eq!(problems.len(), 1);
        assert!(problems[0].message.contains("missing `1`, `2`, `3`, `4`"));
        assert!(errors(&problems).is_empty());
    }

    #[test]
    fn index_sequences_are_checked_separately_for_each_lipid() {
        let summaries = [
            summary("Total", "1", "A", "10.1/x"),
            summary("Total", "3", "B", "10.1/x"),
            summary("Triacylglycerol", "1", "C", "10.1/x"),
            summary("Triacylglycerol", "2", "D", "10.1/x"),
        ];
        let problems = check_directory("D", "Name1997", &summaries, &[]);
        assert_eq!(problems.len(), 1);
        assert!(problems[0].message.contains("Lipid` `Total`"));
        assert!(problems[0].message.contains("missing `2`"));
    }

    #[test]
    fn compound_indices_are_not_compared_with_root_level_sequence() {
        let summaries = [
            summary("Total", "4.2.1.8", "A", "10.1/x"),
            summary("Total", "4.2.1.9", "B", "10.1/x"),
        ];
        assert!(check_directory("D", "Name1997", &summaries, &[]).is_empty());
    }

    #[test]
    fn common_doi_requires_one_doi_for_all_summaries() {
        let summaries = [
            summary("Total", "1", "A", "10.1/x"),
            summary("Total", "2", "B", "10.1/x"),
        ];
        assert_eq!(common_doi(&summaries), Some("10.1/x"));
        let mut internal = summaries[1].clone();
        internal.ids = vec![id::internal("Lab", 123)];
        assert_eq!(common_doi(&[summaries[0].clone(), internal]), None);
        let both = Summary {
            ids: vec![id::both("Lab", 123, "10.1/x")],
            ..summaries[1].clone()
        };
        assert_eq!(common_doi(&[summaries[0].clone(), both]), Some("10.1/x"));
        assert_eq!(common_doi(&[]), None);
    }

    #[test]
    fn year_in_the_directory_name_is_compared_with_the_date() {
        let summaries = [summary("Total", "1", "A", "10.1/x")];
        let problems = check_directory("D", "Name2001", &summaries, &[]);
        assert_eq!(problems.len(), 1);
        assert!(problems[0].message.contains("ends with 2001"));
        assert!(check_directory("D", "Name", &summaries, &[]).is_empty());
    }

    #[test]
    fn unexpected_files_are_warned_about() {
        let files = [FileEntry {
            path: PathBuf::from("D/README.m"),
            relative: "D/README.m".to_owned(),
            file_name: "README.m".to_owned(),
        }];
        let problems = check_directory("D", "Name", &[], &files);
        assert_eq!(problems.len(), 1);
        assert!(problems[0].message.contains("misspelled README.md"));
    }
}

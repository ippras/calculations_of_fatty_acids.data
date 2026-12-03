//! README.md для папок с CSV и сводный README каталога (`--readme`).
//!
//! Команда читает только поля, необходимые для оглавления (ID, Index, Lipid,
//! Name и Species). Она не запускает полную проверку CSV: за неё отвечает `--check`.

use crate::{
    catalog::{self, FileEntry},
    check::Summary,
    columns,
    directory,
    id,
    lipid,
    problem::Problem,
    table::Table,
    text,
};
use std::{
    collections::BTreeSet,
    fs,
    io,
    path::{Path, PathBuf},
};

pub const FILE_NAME: &str = "README.md";

/// Данные, необходимые для README. Отдельно от результата полной проверки.
struct DatasetDirectory {
    path: PathBuf,
    relative: String,
    name: String,
    doi: Option<String>,
    summaries: Vec<Summary>,
}

/// Вид не определён (`Fragaria sp.`): в README это не курсив.
const UNSPECIFIED_SPECIES: &str = "sp.";

/// Текст README.md.
pub fn render(directory_name: &str, doi: Option<&str>, summaries: &[Summary]) -> String {
    let heading = match doi {
        Some(doi) => format!("[{directory_name}](https://doi.org/{doi})"),
        None => escape(directory_name),
    };
    let sections = render_lipid_sections(summaries, "###");
    format!("# {heading}\n\n{sections}\n")
}

/// Объединённый README корня: все корректные каталоги с CSV и их записи.
fn render_combined(directories: &[&DatasetDirectory]) -> String {
    let mut sections = Vec::new();
    for directory in directories {
        let readme_path = format!("{}/README.md", escape_link_path(&directory.relative));
        let lipid_sections = render_lipid_sections(&directory.summaries, "###");
        let id_line = directory
            .doi
            .as_ref()
            .map(|doi| format!("\n\nDOI: [{doi}](https://doi.org/{doi})"))
            .unwrap_or_default();
        sections.push(format!(
            "## [{}]({readme_path}){id_line}\n\n{lipid_sections}",
            escape(&directory.name)
        ));
    }
    format!("# Catalog\n\n{}\n", sections.join("\n\n"))
}

fn render_lipid_sections(summaries: &[Summary], heading: &str) -> String {
    let mut lipids: Vec<&str> = summaries
        .iter()
        .map(|summary| summary.lipid.as_str())
        .collect();
    lipids.sort_by_key(|lipid_name| (lipid::readme_position(lipid_name), *lipid_name));
    lipids.dedup();

    lipids
        .into_iter()
        .map(|lipid_name| {
            let mut entries: Vec<&Summary> = summaries
                .iter()
                .filter(|summary| summary.lipid == lipid_name)
                .collect();
            entries.sort_by(|left, right| {
                crate::index::compare(&left.index, &right.index)
                    .then_with(|| left.file_name.cmp(&right.file_name))
            });
            let lines: Vec<String> = entries
                .iter()
                .map(|summary| {
                    format!(
                        "{}. **{}**: {}",
                        summary.index,
                        escape(&summary.name),
                        format_species_list(&summary.species)
                    )
                })
                .collect();
            format!("{heading} {lipid_name}\n\n{}", lines.join("\n"))
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn escape_link_path(path: &str) -> String {
    path.split('/')
        .map(|part| part.replace(' ', "%20").replace('(', "%28").replace(')', "%29"))
        .collect::<Vec<_>>()
        .join("/")
}

/// `Species` — RON-список видов; каждый элемент форматируется отдельно.
fn format_species_list(species: &str) -> String {
    match ron::from_str::<Vec<String>>(species) {
        Ok(species) => species
            .iter()
            .map(|species| format_species(species))
            .collect::<Vec<_>>()
            .join(", "),
        Err(_) => format_species(species),
    }
}

/// Совпадает ли существующий README.md с ожидаемым. Переводы строк и пустые
/// строки в конце не важны: git на Windows может менять `\n` на `\r\n`.
pub fn is_up_to_date(existing: &str, expected: &str) -> bool {
    normalize(existing) == normalize(expected)
}

fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n").trim_end().to_owned()
}

/// Вид (`Species`) курсивом. Если он заканчивается на `sp.`, то курсивом идёт
/// только род, а `sp.` остаётся обычным текстом: `_Fragaria_ sp.`. Один `sp.`
/// (без рода) тоже не курсив.
fn format_species(species: &str) -> String {
    if species == UNSPECIFIED_SPECIES {
        return species.to_owned();
    }
    if let Some(genus) = species
        .strip_suffix(UNSPECIFIED_SPECIES)
        .and_then(|rest| rest.strip_suffix(' '))
    {
        let genus = genus.trim_end();
        if !genus.is_empty() {
            return format!("_{}_ {UNSPECIFIED_SPECIES}", escape(genus));
        }
    }
    format!("_{}_", escape(species))
}

/// Экранирует символы, которые markdown принял бы за разметку.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if matches!(character, '\\' | '*' | '_' | '`') {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

#[derive(Default)]
pub struct SyncReport {
    pub changed: Vec<String>,
    pub problems: Vec<Problem>,
}

/// Создаёт или обновляет README во всех каталогах с CSV и сводный README в root.
/// Не запускает `check_file`: использует только метаданные, нужные для списка.
pub fn apply(root: &Path) -> SyncReport {
    let mut report = SyncReport::default();
    let scanned = catalog::scan(root, &mut report.problems);
    let mut datasets = Vec::new();

    for directory in scanned {
        let mut summaries = Vec::new();
        let mut directory_failed = false;
        for file in &directory.csv_files {
            match read_summary(file) {
                Ok(summary) => summaries.push(summary),
                Err(message) => {
                    report
                        .problems
                        .push(Problem::error(&file.relative, message));
                    directory_failed = true;
                }
            }
        }
        if directory_failed || summaries.is_empty() {
            continue;
        }

        let doi = directory::common_doi(&summaries).map(str::to_owned);
        datasets.push(DatasetDirectory {
            path: directory.path,
            relative: directory.relative,
            name: directory.name,
            doi,
            summaries,
        });
    }

    for directory in &datasets {
        let expected = render(&directory.name, directory.doi.as_deref(), &directory.summaries);
        let label = text::join(&directory.relative, FILE_NAME);
        write_one(
            &directory.path.join(FILE_NAME),
            label,
            &expected,
            &mut report,
        );
    }

    // Если CSV лежат непосредственно в root, README этой папки уже является
    // корневым README. Иначе создаём сводный README по дочерним каталогам.
    let root_is_dataset = datasets
        .iter()
        .any(|directory| directory.path.as_path() == root);
    if !root_is_dataset && !datasets.is_empty() {
        let references: Vec<&DatasetDirectory> = datasets.iter().collect();
        let expected = render_combined(&references);
        write_one(
            &root.join(FILE_NAME),
            FILE_NAME.to_owned(),
            &expected,
            &mut report,
        );
    }
    report
}

/// Собирает ровно те данные, которые нужны для одной записи README.
fn read_summary(file: &FileEntry) -> Result<Summary, String> {
    let text = fs::read_to_string(&file.path).map_err(|error| format!("cannot read file: {error}"))?;
    let table = Table::parse(&text).map_err(|error| format!("cannot parse csv: {error}"))?;
    let first = table
        .rows
        .first()
        .ok_or_else(|| "cannot build README: csv has no data rows".to_owned())?;

    let required = |name: &str| -> Result<usize, String> {
        let positions: Vec<usize> = table
            .header
            .iter()
            .enumerate()
            .filter_map(|(index, column)| (column == name).then_some(index))
            .collect();
        match positions.as_slice() {
            [position] => Ok(*position),
            [] => Err(format!("cannot build README: missing column `{name}`")),
            _ => Err(format!("cannot build README: column `{name}` occurs more than once")),
        }
    };
    let id_position = required(columns::ID)?;
    let index_position = required(columns::INDEX)?;
    let lipid_position = required(columns::LIPID)?;
    let name_position = required(columns::NAME)?;
    let species_position = required(columns::SPECIES)?;

    let constant_value = |position: usize, name: &str| -> Result<String, String> {
        let first_value = first[position].trim();
        if first_value.is_empty() {
            return Err(format!("cannot build README: column `{name}` is empty"));
        }
        if table
            .rows
            .iter()
            .any(|row| row[position].trim() != first_value)
        {
            return Err(format!(
                "cannot build README: column `{name}` has different values within the file"
            ));
        }
        Ok(first_value.to_owned())
    };

    let mut ids = BTreeSet::new();
    for (row_index, row) in table.rows.iter().enumerate() {
        let text = row[id_position].trim();
        let parsed = id::parse(text).map_err(|error| {
            format!("cannot build README: invalid `ID` at row {}: {error}", row_index + 2)
        })?;
        if let Some(doi) = parsed.doi.as_deref() {
            if !crate::check::is_valid_doi(doi) {
                return Err(format!("cannot build README: invalid DOI value in `ID`: `{doi}`"));
            }
        }
        ids.insert(parsed);
    }
    let doi_values: BTreeSet<&str> = ids
        .iter()
        .filter_map(|identifier| identifier.doi.as_deref())
        .collect();
    if doi_values.len() > 1 {
        return Err(format!(
            "cannot build README: `ID.doi` must have one value per file, found {}",
            crate::text::quote_list(doi_values.iter().copied())
        ));
    }
    let index = constant_value(index_position, columns::INDEX)?;
    let name = constant_value(name_position, columns::NAME)?;
    let species = constant_value(species_position, columns::SPECIES)?;

    let parsed_lipids = table
        .rows
        .iter()
        .map(|row| lipid::parse(row[lipid_position].trim()).map(|parsed| parsed.name.to_owned()))
        .collect::<Result<BTreeSet<_>, _>>()
        .map_err(|error| format!("cannot build README: invalid `Lipid`: {error}"))?;
    if parsed_lipids.len() != 1 {
        return Err(
            "cannot build README: `Lipid` has different base values within the file".to_owned(),
        );
    }
    let lipid = parsed_lipids.into_iter().next().unwrap_or_default();

    Ok(Summary {
        relative: file.relative.clone(),
        file_name: file.file_name.clone(),
        ids: ids.into_iter().collect(),
        index,
        year: String::new(),
        month: String::new(),
        day: String::new(),
        genus: String::new(),
        species,
        name,
        lipid,
    })
}

/// Синхронизация одного README: запись только при реальном изменении.
fn write_one(path: &Path, label: String, expected: &str, report: &mut SyncReport) {
    match fs::read_to_string(path) {
        Ok(existing) if is_up_to_date(&existing, expected) => return,
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => {
            report
                .problems
                .push(Problem::error(label, format!("cannot read file: {error}")));
            return;
        }
    }
    match fs::write(path, expected) {
        Ok(()) => report.changed.push(format!("{label}: written")),
        Err(error) => report
            .problems
            .push(Problem::error(label, format!("cannot write file: {error}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(lipid: &str, index: &str, name: &str, species: &str) -> Summary {
        Summary {
            relative: format!("D/{lipid}{index}.csv"),
            file_name: format!("{lipid}{index}.csv"),
            ids: vec![id::doi("10.1/x")],
            index: index.to_owned(),
            year: "1997".to_owned(),
            month: "08".to_owned(),
            day: "01".to_owned(),
            genus: String::new(),
            species: ron::to_string(&vec![species.to_owned()]).unwrap(),
            name: name.to_owned(),
            lipid: lipid.to_owned(),
        }
    }

    #[test]
    fn matches_the_reference_layout() {
        let summaries = [
            summary("Triacylglycerol", "3", "RHA-274", "Helianthus annuus"),
            summary("Total", "2", "HA-OL9", "Helianthus annuus"),
            summary("Total", "1", "RHA-274", "Helianthus annuus"),
        ];
        let expected = "\
# [Álvarez‐Ortega1997](https://doi.org/10.1007/s11745-997-0106-0)

### Total

1. **RHA-274**: _Helianthus annuus_
2. **HA-OL9**: _Helianthus annuus_

### Triacylglycerol

3. **RHA-274**: _Helianthus annuus_
";
        assert_eq!(
            render("Álvarez‐Ortega1997", Some("10.1007/s11745-997-0106-0"), &summaries),
            expected
        );
    }

    #[test]
    fn combined_readme_links_each_dataset() {
        let summaries = [summary("Total", "1", "Oil", "Helianthus annuus")];
        let directory = DatasetDirectory {
            path: std::path::PathBuf::from("data/Author1997"),
            relative: "Author1997".to_owned(),
            name: "Author1997".to_owned(),
            doi: Some("10.1/x".to_owned()),
            summaries: summaries.to_vec(),
        };
        let text = render_combined(&[&directory]);
        assert!(text.contains("## [Author1997](Author1997/README.md)"));
        assert!(text.contains("DOI: [10.1/x](https://doi.org/10.1/x)"));
        assert!(text.contains("### Total"));
        assert!(text.contains("### Total\n\n1. **Oil**"));
    }

    #[test]
    fn indices_are_sorted_numerically_by_component() {
        let summaries = [
            summary("Total", "10", "J", "S"),
            summary("Total", "2", "B", "S"),
        ];
        let text = render("D", Some("10.1/x"), &summaries);
        assert!(text.find("2. **B**").unwrap() < text.find("10. **J**").unwrap());
    }

    #[test]
    fn multi_part_indices_are_sorted_naturally() {
        let summaries = [
            summary("Total", "2.10", "D", "S"),
            summary("Total", "10", "F", "S"),
            summary("Total", "2.2", "C", "S"),
            summary("Total", "2.1", "B", "S"),
            summary("Total", "2", "A", "S"),
        ];
        let text = render("D", Some("10.1/x"), &summaries);
        let positions: Vec<usize> = ["**A**", "**B**", "**C**", "**D**", "**F**"]
            .iter()
            .map(|name| text.find(name).unwrap())
            .collect();
        assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn unknown_lipids_follow_the_known_ones() {
        let summaries = [
            summary("Zeta", "1", "A", "S"),
            summary("Triacylglycerol", "1", "A", "S"),
        ];
        let text = render("D", Some("10.1/x"), &summaries);
        assert!(text.find("### Triacylglycerol").unwrap() < text.find("### Zeta").unwrap());
    }

    #[test]
    fn sp_is_not_italic() {
        assert_eq!(format_species("Fragaria sp."), "_Fragaria_ sp.");
        assert_eq!(format_species("Fragaria  sp."), "_Fragaria_ sp.");
        assert_eq!(format_species("sp."), "sp.");
        assert_eq!(format_species("Helianthus annuus"), "_Helianthus annuus_");
        // `sp.` внутри слова — не пометка вида
        assert_eq!(format_species("Fragaria insp."), "_Fragaria insp._");
        let summaries = [summary("Total", "1", "A", "Fragaria sp.")];
        assert!(render("D", Some("10.1/x"), &summaries).contains("**A**: _Fragaria_ sp.\n"));
    }

    #[test]
    fn mixture_species_are_all_rendered() {
        let summaries = [summary("Total", "1", "Oil blend", "Olea europaea")];
        let mut mixture = summaries[0].clone();
        mixture.species = ron::to_string(&vec![
            "Olea europaea".to_owned(),
            "Gossypium sp.".to_owned(),
        ])
        .unwrap();
        let text = render("D", Some("10.1/x"), &[mixture]);
        assert!(text.contains("_Olea europaea_, _Gossypium_ sp."));
    }

    #[test]
    fn markdown_characters_are_escaped() {
        let summaries = [summary("Total", "1", "a_b*", "S")];
        assert!(render("D", Some("10.1/x"), &summaries).contains("**a\\_b\\***"));
    }

    #[test]
    fn line_endings_and_trailing_blank_lines_do_not_matter() {
        assert!(is_up_to_date("a\r\nb\r\n\r\n", "a\nb\n"));
        assert!(!is_up_to_date("a\nc\n", "a\nb\n"));
    }
}

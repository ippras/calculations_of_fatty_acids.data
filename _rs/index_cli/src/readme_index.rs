//! Генерация корневого README.md и, опционально, промежуточных README.md (`--readme`).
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

/// Данные, необходимые для README. Отдельно от результата полной проверки.
struct DatasetDirectory {
    path: PathBuf,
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

/// Объединённый README текущей папки: все наборы данных в её поддереве.
/// При отключённых промежуточных файлах разделы встраиваются в корневой документ;
/// при включённых — заголовки ведут на локальные README.md.
fn render_combined(
    directories: &[&DatasetDirectory],
    base_directory: &Path,
    file_name: &str,
    link_to_intermediate: bool,
) -> String {
    let mut sections = Vec::new();
    for directory in directories {
        let relative = relative_directory_path(base_directory, &directory.path)
            .unwrap_or_default();
        let index_path = if relative.is_empty() {
            file_name.to_owned()
        } else {
            format!("{}/{file_name}", escape_link_path(&relative))
        };
        let lipid_sections = render_lipid_sections(&directory.summaries, "###");
        let id_line = directory
            .doi
            .as_ref()
            .map(|doi| format!("\n\nDOI: [{doi}](https://doi.org/{doi})"))
            .unwrap_or_default();
        // Если CSV лежат непосредственно в текущей папке, ссылка вела бы на
        // этот же README.md. Для неё оставляем обычный заголовок.
        let heading = if link_to_intermediate && !relative.is_empty() {
            format!("## [{}]({index_path})", escape(&directory.name))
        } else {
            format!("## {}", escape(&directory.name))
        };
        sections.push(format!("{heading}{id_line}\n\n{lipid_sections}"));
    }
    format!("# Catalog\n\n{}\n", sections.join("\n\n"))
}

fn relative_directory_path(base: &Path, path: &Path) -> Option<String> {
    path.strip_prefix(base)
        .ok()?
        .components()
        .map(|component| component.as_os_str().to_str())
        .collect::<Option<Vec<_>>>()
        .map(|parts| parts.join("/"))
}

fn render_lipid_sections(summaries: &[Summary], heading: &str) -> String {
    let mut lipids: Vec<&str> = summaries
        .iter()
        .map(|summary| summary.lipid.as_str())
        .collect();
    lipids.sort_by_key(|lipid_name| (lipid::md_index_position(lipid_name), *lipid_name));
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

/// Совпадает ли существующий Markdown-файл индекса с ожидаемым. Переводы строк и пустые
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

/// Генерирует Markdown-файл с заданным именем.
/// Не запускает `check_file`: использует только метаданные, нужные для списка.
pub fn apply_named(root: &Path, file_name: &str, write_intermediate: bool) -> SyncReport {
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
            name: directory.name,
            doi,
            summaries,
        });
    }

    if datasets.is_empty() {
        return report;
    }

    // Корневой README агрегирует всё дерево. Если CSV лежат прямо в root,
    // они включаются в общий список без ссылки на сам README.
    let root_dataset = datasets
        .iter()
        .find(|directory| directory.path.as_path() == root);
    if datasets.len() == 1 && root_dataset.is_some() {
        let directory = root_dataset.expect("checked above");
        let expected = render(&directory.name, directory.doi.as_deref(), &directory.summaries);
        write_one(
            &root.join(file_name),
            file_name.to_owned(),
            &expected,
            &mut report,
        );
    } else {
        let references: Vec<&DatasetDirectory> = datasets.iter().collect();
        let expected = render_combined(&references, root, file_name, write_intermediate);
        write_one(
            &root.join(file_name),
            file_name.to_owned(),
            &expected,
            &mut report,
        );
    }

    if write_intermediate {
        // Для каждой папки с CSV-потомками создаём README.md. Поэтому для
        // `A/B/C/file.csv` файлы появятся в C, B и A, а не только в C.
        let mut folders = BTreeSet::new();
        for dataset in &datasets {
            let mut folder = dataset.path.as_path();
            while folder != root {
                if !folder.starts_with(root) {
                    break;
                }
                folders.insert(folder.to_path_buf());
                let Some(parent) = folder.parent() else {
                    break;
                };
                folder = parent;
            }
        }

        for folder in folders {
            let descendants: Vec<&DatasetDirectory> = datasets
                .iter()
                .filter(|dataset| dataset.path.starts_with(&folder))
                .collect();
            if descendants.is_empty() {
                continue;
            }

            let expected = if descendants.len() == 1 && descendants[0].path == folder {
                let dataset = descendants[0];
                render(&dataset.name, dataset.doi.as_deref(), &dataset.summaries)
            } else {
                // README промежуточной папки содержит сводку всего её поддерева;
                // ссылки на локальные README вычисляются относительно этой папки.
                render_combined(&descendants, &folder, file_name, true)
            };
            let label = relative_directory_path(root, &folder)
                .map(|relative| text::join(&relative, file_name))
                .unwrap_or_else(|| file_name.to_owned());
            write_one(
                &folder.join(file_name),
                label,
                &expected,
                &mut report,
            );
        }
    }

    report
}

/// Собирает ровно те данные, которые нужны для одной записи INDEX.
fn read_summary(file: &FileEntry) -> Result<Summary, String> {
    let text = fs::read_to_string(&file.path).map_err(|error| format!("cannot read file: {error}"))?;
    let table = Table::parse(&text).map_err(|error| format!("cannot parse csv: {error}"))?;
    let first = table
        .rows
        .first()
        .ok_or_else(|| "cannot build INDEX: csv has no data rows".to_owned())?;

    let required = |name: &str| -> Result<usize, String> {
        let positions: Vec<usize> = table
            .header
            .iter()
            .enumerate()
            .filter_map(|(index, column)| (column == name).then_some(index))
            .collect();
        match positions.as_slice() {
            [position] => Ok(*position),
            [] => Err(format!("cannot build INDEX: missing column `{name}`")),
            _ => Err(format!("cannot build INDEX: column `{name}` occurs more than once")),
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
            return Err(format!("cannot build INDEX: column `{name}` is empty"));
        }
        if table
            .rows
            .iter()
            .any(|row| row[position].trim() != first_value)
        {
            return Err(format!(
                "cannot build INDEX: column `{name}` has different values within the file"
            ));
        }
        Ok(first_value.to_owned())
    };

    let mut ids = BTreeSet::new();
    for (row_index, row) in table.rows.iter().enumerate() {
        let text = row[id_position].trim();
        let parsed = id::parse(text).map_err(|error| {
            format!("cannot build INDEX: invalid `ID` at row {}: {error}", row_index + 2)
        })?;
        if let Some(doi) = parsed.doi.as_deref() {
            if !crate::check::is_valid_doi(doi) {
                return Err(format!("cannot build INDEX: invalid DOI value in `ID`: `{doi}`"));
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
            "cannot build INDEX: `ID.doi` must have one value per file, found {}",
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
        .map_err(|error| format!("cannot build INDEX: invalid `Lipid`: {error}"))?;
    if parsed_lipids.len() != 1 {
        return Err(
            "cannot build INDEX: `Lipid` has different base values within the file".to_owned(),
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

/// Синхронизация одного INDEX: запись только при реальном изменении.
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
    fn combined_readme_links_each_dataset_when_intermediate_files_are_enabled() {
        let summaries = [summary("Total", "1", "Oil", "Helianthus annuus")];
        let directory = DatasetDirectory {
            path: std::path::PathBuf::from("data/Author1997"),
            name: "Author1997".to_owned(),
            doi: None,
            summaries: summaries.to_vec(),
        };
        let base = std::path::Path::new("data");
        let linked = render_combined(&[&directory], base, "README.md", true);
        assert!(linked.contains("## [Author1997](Author1997/README.md)"));
        let standalone = render_combined(&[&directory], base, "README.md", false);
        assert!(standalone.contains("## Author1997"));
        assert!(!standalone.contains("Author1997/README.md"));
    }

    #[test]
    fn intermediate_readmes_are_opt_in() {
        use std::time::{SystemTime, UNIX_EPOCH};

        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("index-cli-readme-{nonce}"));
        let dataset = root.join("Group").join("SubGroup").join("Author2025");
        std::fs::create_dir_all(&dataset).unwrap();
        std::fs::write(
            dataset.join("sample.csv"),
            concat!(
                "ID,Index,Year,Genus,Species,Name,Lipid\n",
                "\"(doi:\"\"10.1234/example\"\")\",1,2025,\"[\"\"Acer\"\"]\",\"[\"\"Acer ginnala\"\"]\",A. ginnala,Neutral\n"
            ),
        )
        .unwrap();

        let report = apply_named(&root, "README.md", false);
        assert!(report.problems.is_empty(), "{:?}", report.problems);
        assert!(root.join("README.md").is_file());
        assert!(!dataset.join("README.md").exists());
        assert!(!root.join("Group").join("README.md").exists());
        assert!(!root.join("Group").join("SubGroup").join("README.md").exists());
        let root_readme = std::fs::read_to_string(root.join("README.md")).unwrap();
        assert!(root_readme.contains("## Author2025"));
        assert!(!root_readme.contains("Author2025/README.md"));

        let report = apply_named(&root, "README.md", true);
        assert!(report.problems.is_empty(), "{:?}", report.problems);
        assert!(dataset.join("README.md").is_file());
        let group_readme = root.join("Group").join("README.md");
        let subgroup_readme = root.join("Group").join("SubGroup").join("README.md");
        assert!(group_readme.is_file());
        assert!(subgroup_readme.is_file());
        let group_text = std::fs::read_to_string(group_readme).unwrap();
        let subgroup_text = std::fs::read_to_string(subgroup_readme).unwrap();
        assert!(group_text.contains("Author2025"));
        assert!(subgroup_text.contains("Author2025"));
        let root_readme = std::fs::read_to_string(root.join("README.md")).unwrap();
        assert!(root_readme.contains("## [Author2025](Group/SubGroup/Author2025/README.md)"));

        std::fs::remove_dir_all(root).unwrap();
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

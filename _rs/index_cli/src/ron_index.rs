//! Единый корневой index.ron для CSV-файлов во всём дереве каталога и, по запросу,
//! локальные промежуточные индексы во всех каталогах на пути к CSV.
//!
//! Индекс содержит относительный путь, хеш исходных байтов CSV и метаданные из
//! колонок CSV. Скрытые файлы и каталоги (начинающиеся с `.`) пропускаются.

use crate::{
    catalog::FileEntry,
    lipid,
    problem::Problem,
    table::Table,
};
use serde::Serialize;
use std::{
    collections::{hash_map::DefaultHasher, BTreeMap, BTreeSet},
    fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
};
use walkdir::{DirEntry, WalkDir};

const OUTPUT_FILE: &str = "index.ron";

#[derive(Serialize)]
struct CatalogIndex {
    version: u8,
    entries: Vec<IndexEntry>,
}

#[derive(Serialize)]
struct IndexEntry {
    path: String,
    hash: u64,
    meta: Vec<(String, String)>,
}

#[derive(Default)]
pub struct IndexReport {
    pub changed: Vec<String>,
    pub problems: Vec<Problem>,
}

/// Рекурсивно индексирует CSV-файлы в одном `<root>/index.ron`. При `write_intermediate`
/// дополнительно создаёт локальный `index.ron` в каждой папке с CSV-потомками.
/// Каждый такой индекс содержит все CSV из своего поддерева, с локальными относительными путями.
pub fn apply(root: &Path, write_intermediate: bool) -> IndexReport {
    let mut report = IndexReport::default();
    let files = find_csv_files(root, &mut report.problems);

    if files.is_empty() {
        report.problems.push(Problem::error(
            OUTPUT_FILE,
            "no CSV files found; index.ron was not written",
        ));
        return report;
    }

    let mut root_entries = Vec::with_capacity(files.len());
    let mut intermediate_entries: BTreeMap<PathBuf, Vec<IndexEntry>> = BTreeMap::new();

    for file in files {
        let bytes = match fs::read(&file.path) {
            Ok(bytes) => bytes,
            Err(error) => {
                report.problems.push(Problem::error(
                    &file.relative,
                    format!("cannot read file: {error}"),
                ));
                continue;
            }
        };

        let mut metadata = match collect_csv_metadata(&bytes) {
            Ok(metadata) => metadata,
            Err(message) => {
                report.problems.push(Problem::warning(&file.relative, message));
                BTreeSet::new()
            }
        };
        let existing_keys: BTreeSet<String> =
            metadata.iter().map(|(key, _)| key.clone()).collect();
        metadata.extend(
            filename_metadata(&file.file_name)
                .into_iter()
                .filter(|(key, _)| !existing_keys.contains(key)),
        );
        let hash = hash_bytes(&bytes);
        let meta: Vec<(String, String)> = metadata.into_iter().collect();

        root_entries.push(IndexEntry {
            path: file.relative.clone(),
            hash,
            meta: meta.clone(),
        });

        if write_intermediate {
            // Записываем эту CSV-запись в индекс каждой папки между её родителем
            // и root включительно, кроме самого root: там будет общий index.ron.
            let mut directory = file.path.parent();
            while let Some(parent) = directory {
                if parent == root || !parent.starts_with(root) {
                    break;
                }
                let local_path = relative_path(parent, &file.path)
                    .unwrap_or_else(|| file.file_name.clone());
                intermediate_entries
                    .entry(parent.to_path_buf())
                    .or_default()
                    .push(IndexEntry {
                        path: local_path,
                        hash,
                        meta: meta.clone(),
                    });
                directory = parent.parent();
            }
        }
    }

    // Не затираем существующий индекс пустым результатом (например, если все
    // найденные CSV недоступны для чтения).
    if root_entries.is_empty() {
        report.problems.push(Problem::error(
            OUTPUT_FILE,
            "no readable CSV files; existing index.ron was left unchanged",
        ));
        return report;
    }

    // Каждый промежуточный индекс содержит все CSV из поддерева своей папки.
    // Пути относительны папке, в которой находится соответствующий index.ron.
    for (directory, entries) in intermediate_entries {
        let label = relative_path(root, &directory.join(OUTPUT_FILE))
            .unwrap_or_else(|| OUTPUT_FILE.to_owned());
        match serialize_index(entries) {
            Ok(expected) => write_index(
                &directory.join(OUTPUT_FILE),
                &label,
                &expected,
                &mut report,
            ),
            Err(error) => report.problems.push(Problem::error(
                label,
                format!("cannot serialize RON index: {error}"),
            )),
        }
    }

    match serialize_index(root_entries) {
        Ok(expected) => write_index(
            &root.join(OUTPUT_FILE),
            OUTPUT_FILE,
            &expected,
            &mut report,
        ),
        Err(error) => report.problems.push(Problem::error(
            OUTPUT_FILE,
            format!("cannot serialize RON index: {error}"),
        )),
    }
    report
}

fn serialize_index(mut entries: Vec<IndexEntry>) -> Result<String, String> {
    entries.sort_by(|left, right| left.path.cmp(&right.path));
    let index = CatalogIndex {
        version: 1,
        entries,
    };
    ron::ser::to_string_pretty(&index, ron::ser::PrettyConfig::default())
        .map(|text| format!("{text}\n"))
        .map_err(|error| error.to_string())
}

/// Сканирует все CSV, не заходя в скрытые файлы и каталоги.
/// В отличие от каталожного сканера здесь учитываются и CSV с `_` в начале имени.
fn find_csv_files(root: &Path, problems: &mut Vec<Problem>) -> Vec<FileEntry> {
    let mut files = Vec::new();
    let walker = WalkDir::new(root)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|entry| entry.depth() == 0 || !is_hidden(entry));

    for result in walker {
        let entry = match result {
            Ok(entry) => entry,
            Err(error) => {
                problems.push(Problem::error(root.display().to_string(), error.to_string()));
                continue;
            }
        };
        if !entry.file_type().is_file()
            || entry.path().extension().and_then(|extension| extension.to_str()) != Some("csv")
        {
            continue;
        }

        let Some(file_name) = entry.path().file_name().and_then(|name| name.to_str()) else {
            problems.push(Problem::error(
                entry.path().display().to_string(),
                "file name is not valid UTF-8",
            ));
            continue;
        };
        let Some(relative) = relative_path(root, entry.path()) else {
            problems.push(Problem::error(
                entry.path().display().to_string(),
                "path is not valid UTF-8",
            ));
            continue;
        };

        files.push(FileEntry {
            path: entry.path().to_path_buf(),
            relative,
            file_name: file_name.to_owned(),
        });
    }

    files
}

fn is_hidden(entry: &DirEntry) -> bool {
    entry
        .file_name()
        .to_str()
        .is_some_and(|name| name.starts_with('.'))
}

fn relative_path(root: &Path, path: &Path) -> Option<String> {
    path.strip_prefix(root)
        .ok()?
        .components()
        .map(|component| component.as_os_str().to_str())
        .collect::<Option<Vec<_>>>()
        .map(|parts| parts.join("/"))
}

/// Собирает доступные метаданные из текущей и прежней схем CSV.
/// Необязательные Author и Replication сохраняются, если такие колонки есть.
fn collect_csv_metadata(bytes: &[u8]) -> Result<BTreeSet<(String, String)>, String> {
    let text = std::str::from_utf8(bytes)
        .map_err(|error| format!("cannot decode CSV as UTF-8: {error}"))?;
    let table = Table::parse(text).map_err(|error| format!("cannot parse CSV: {error}"))?;
    let mut metadata = BTreeSet::new();

    add_array_column_aliases(&table, &["Author", "Authors"], "Author", &mut metadata)?;
    add_column_strings(&table, "Index", "Index", &mut metadata)?;
    add_column_strings(&table, "Name", "Name", &mut metadata)?;
    add_column_strings(&table, "Replication", "Replication", &mut metadata)?;

    add_array_column(&table, "Genus", "Genus", &mut metadata)?;
    add_array_column(&table, "Species", "Species", &mut metadata)?;

    // Старый формат хранит дату в Date; новый — в Year/Month/Day.
    if column_position(&table, "Date")?.is_some() {
        add_column_strings(&table, "Date", "Date", &mut metadata)?;
    } else {
        add_composed_dates(&table, &mut metadata)?;
    }

    // Поддерживаются оба названия колонки: Lipids в прежней схеме и Lipid в текущей.
    let lipid_column = column_position(&table, "Lipids")?
        .or(column_position(&table, "Lipid")?);
    if let Some(position) = lipid_column {
        let mut stereospecific_numbers = BTreeSet::new();
        for row in &table.rows {
            let Some(value) = row.get(position).map(|value| value.trim()) else {
                continue;
            };
            if value.is_empty() {
                continue;
            }
            match lipid::parse(value) {
                Ok(parsed) => {
                    metadata.insert(("Lipids".to_owned(), parsed.name));
                    if let Some(numbers) = parsed.stereospecific_numbers {
                        stereospecific_numbers.insert(
                            numbers.iter().map(u8::to_string).collect::<Vec<_>>().join(","),
                        );
                    }
                }
                Err(_) => {
                    metadata.insert(("Lipids".to_owned(), value.to_owned()));
                }
            }
        }
        for numbers in stereospecific_numbers {
            metadata.insert(("StereospecificNumbers".to_owned(), numbers));
        }
    }

    // В старой CSV-схеме этот столбец присутствовал отдельно.
    if column_position(&table, "StereospecificNumbers")?.is_some() {
        add_number_list_column(&table, "StereospecificNumbers", &mut metadata)?;
    }

    Ok(metadata)
}

fn column_position(table: &Table, name: &str) -> Result<Option<usize>, String> {
    let positions: Vec<usize> = table
        .header
        .iter()
        .enumerate()
        .filter_map(|(index, column)| (column == name).then_some(index))
        .collect();
    match positions.as_slice() {
        [] => Ok(None),
        [position] => Ok(Some(*position)),
        _ => Err(format!("CSV column `{name}` occurs more than once")),
    }
}

fn add_column_strings(
    table: &Table,
    column: &str,
    key: &str,
    metadata: &mut BTreeSet<(String, String)>,
) -> Result<(), String> {
    if let Some(position) = column_position(table, column)? {
        for row in &table.rows {
            if let Some(value) = row.get(position).map(|value| value.trim()) {
                if !value.is_empty() {
                    metadata.insert((key.to_owned(), value.to_owned()));
                }
            }
        }
    }
    Ok(())
}

fn add_array_column_aliases(
    table: &Table,
    columns: &[&str],
    key: &str,
    metadata: &mut BTreeSet<(String, String)>,
) -> Result<(), String> {
    for column in columns {
        add_array_column(table, column, key, metadata)?;
    }
    Ok(())
}

fn add_array_column(
    table: &Table,
    column: &str,
    key: &str,
    metadata: &mut BTreeSet<(String, String)>,
) -> Result<(), String> {
    if let Some(position) = column_position(table, column)? {
        for row in &table.rows {
            let Some(value) = row.get(position).map(|value| value.trim()) else {
                continue;
            };
            if value.is_empty() {
                continue;
            }
            match ron::from_str::<Vec<String>>(value) {
                Ok(values) => {
                    for value in values.into_iter().filter(|value| !value.trim().is_empty()) {
                        metadata.insert((key.to_owned(), value));
                    }
                }
                Err(_) => {
                    metadata.insert((key.to_owned(), value.to_owned()));
                }
            }
        }
    }
    Ok(())
}

fn add_composed_dates(
    table: &Table,
    metadata: &mut BTreeSet<(String, String)>,
) -> Result<(), String> {
    let Some(year_position) = column_position(table, "Year")? else {
        return Ok(());
    };
    let month_position = column_position(table, "Month")?;
    let day_position = column_position(table, "Day")?;

    for row in &table.rows {
        let year = row.get(year_position).map(|value| value.trim()).unwrap_or_default();
        if year.is_empty() {
            continue;
        }
        let month = month_position
            .and_then(|position| row.get(position))
            .map(|value| value.trim())
            .filter(|value| !value.is_empty());
        let day = day_position
            .and_then(|position| row.get(position))
            .map(|value| value.trim())
            .filter(|value| !value.is_empty());

        let date = match (month, day) {
            (Some(month), Some(day)) => format!("{year}-{month}-{day}"),
            (Some(month), None) => format!("{year}-{month}"),
            (None, _) => year.to_owned(),
        };
        metadata.insert(("Date".to_owned(), date));
    }
    Ok(())
}

fn add_number_list_column(
    table: &Table,
    column: &str,
    metadata: &mut BTreeSet<(String, String)>,
) -> Result<(), String> {
    if let Some(position) = column_position(table, column)? {
        for row in &table.rows {
            let Some(value) = row.get(position).map(|value| value.trim()) else {
                continue;
            };
            if value.is_empty() {
                continue;
            }
            let compact = if let Ok(numbers) = ron::from_str::<Vec<u8>>(value) {
                numbers.iter().map(u8::to_string).collect::<Vec<_>>().join(",")
            } else {
                value.split(',').map(str::trim).collect::<Vec<_>>().join(",")
            };
            metadata.insert(("StereospecificNumbers".to_owned(), compact));
        }
    }
    Ok(())
}

/// Сегменты `{Key=Value}` из имени CSV — запасной источник только для отсутствующих полей.
fn filename_metadata(file_name: &str) -> BTreeSet<(String, String)> {
    let mut metadata = BTreeSet::new();
    let stem = file_name.strip_suffix(".csv").unwrap_or(file_name);
    let mut remaining = stem;
    while let Some(open) = remaining.find('{') {
        remaining = &remaining[open + 1..];
        let Some(close) = remaining.find('}') else {
            break;
        };
        let field = &remaining[..close];
        if let Some((key, value)) = field.split_once('=') {
            let key = match key.trim() {
                "Author" | "Authors" => "Author",
                "Lipid" | "Lipids" => "Lipids",
                "Index" => "Index",
                "Name" => "Name",
                "Date" => "Date",
                "Genus" => "Genus",
                "Replication" => "Replication",
                "Species" => "Species",
                "StereospecificNumbers" => "StereospecificNumbers",
                other => other,
            };
            if matches!(
                key,
                "Author"
                    | "Date"
                    | "Genus"
                    | "Index"
                    | "Lipids"
                    | "Name"
                    | "Replication"
                    | "Species"
                    | "StereospecificNumbers"
            ) && !value.trim().is_empty()
            {
                let value = if key == "StereospecificNumbers" {
                    value.split(',').map(str::trim).collect::<Vec<_>>().join(",")
                } else {
                    value.trim().to_owned()
                };
                metadata.insert((key.to_owned(), value));
            }
        }
        remaining = &remaining[close + 1..];
    }
    metadata
}

/// 64-битный хеш исходных байтов CSV.
fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

fn write_index(path: &Path, label: &str, expected: &str, report: &mut IndexReport) {
    match fs::read_to_string(path) {
        Ok(existing) if normalize(&existing) == normalize(expected) => return,
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            report.problems.push(Problem::error(
                label,
                format!("cannot read existing index: {error}"),
            ));
            return;
        }
    }

    match fs::write(path, expected) {
        Ok(()) => report.changed.push(format!("{label}: written")),
        Err(error) => report.problems.push(Problem::error(
            label,
            format!("cannot write index: {error}"),
        )),
    }
}

fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n").trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
        time::{SystemTime, UNIX_EPOCH},
    };

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    fn temp_dir() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("index-cli-index-{nonce}-{id}"))
    }

    #[test]
    fn current_csv_columns_become_index_metadata() {
        let csv = concat!(
            "ID,Index,Year,Month,Day,Genus,Species,Name,Lipid,Method,Label,FattyAcid,Value\n",
            "id,2736,2025,07,08,\"[\"\"Acer\"\"]\",\"[\"\"Acer ginnala\"\"]\",A. ginnala,Neutral,Experimental,[],[],1\n"
        );
        let metadata = collect_csv_metadata(csv.as_bytes()).unwrap();
        assert!(metadata.contains(&("Date".to_owned(), "2025-07-08".to_owned())));
        assert!(metadata.contains(&("Genus".to_owned(), "Acer".to_owned())));
        assert!(metadata.contains(&("Species".to_owned(), "Acer ginnala".to_owned())));
        assert!(metadata.contains(&("Index".to_owned(), "2736".to_owned())));
        assert!(metadata.contains(&("Lipids".to_owned(), "Neutral".to_owned())));
        assert!(metadata.contains(&("Name".to_owned(), "A. ginnala".to_owned())));
    }

    #[test]
    fn old_csv_columns_and_optional_metadata_are_supported() {
        let csv = concat!(
            "Author,Date,Genus,Index,Lipids,Name,Replication,Species,StereospecificNumbers\n",
            "A. Author,2025-07-08,Acer,2736,Neutral,A. ginnala,2,Acer ginnala,\"1,2,3\"\n"
        );
        let metadata = collect_csv_metadata(csv.as_bytes()).unwrap();
        assert!(metadata.contains(&("Author".to_owned(), "A. Author".to_owned())));
        assert!(metadata.contains(&("Date".to_owned(), "2025-07-08".to_owned())));
        assert!(metadata.contains(&("Replication".to_owned(), "2".to_owned())));
        assert!(metadata.contains(&("StereospecificNumbers".to_owned(), "1,2,3".to_owned())));
    }

    #[test]
    fn triacylglycerol_positions_are_extracted_from_lipid_column() {
        let csv = concat!(
            "Index,Year,Genus,Species,Name,Lipid\n",
            "1,2025,\"[\"\"Acer\"\"]\",\"[\"\"Acer ginnala\"\"]\",A. ginnala,\"Triacylglycerol([1, 2, 3])\"\n"
        );
        let metadata = collect_csv_metadata(csv.as_bytes()).unwrap();
        assert!(metadata.contains(&("Lipids".to_owned(), "Triacylglycerol".to_owned())));
        assert!(metadata.contains(&(
            "StereospecificNumbers".to_owned(),
            "1,2,3".to_owned()
        )));
    }

    #[test]
    fn filename_metadata_is_a_fallback() {
        let metadata = filename_metadata("{Lipid=Neutral}{Index=2736}{Name=A. Ginnala}.csv");
        assert!(metadata.contains(&("Lipids".to_owned(), "Neutral".to_owned())));
        assert!(metadata.contains(&("Index".to_owned(), "2736".to_owned())));
    }

    #[test]
    fn recursively_indexes_only_non_hidden_csv_files_to_root() {
        let root = temp_dir();
        let nested = root.join("category").join("deep").join("records");
        let hidden = root.join(".hidden").join("records");
        fs::create_dir_all(&nested).unwrap();
        fs::create_dir_all(&hidden).unwrap();
        fs::write(
            nested.join("sample.csv"),
            "Index,Year,Genus,Species,Name,Lipid\n1,2025,Acer,Acer ginnala,A. ginnala,Neutral\n",
        )
        .unwrap();
        fs::write(hidden.join("hidden.csv"), "Index\n2\n").unwrap();
        fs::write(root.join(".hidden.csv"), "Index\n3\n").unwrap();

        let report = apply(&root, false);
        assert!(report.problems.is_empty(), "{:?}", report.problems);
        let generated = fs::read_to_string(root.join(OUTPUT_FILE)).unwrap();
        assert!(generated.contains("category/deep/records/sample.csv"));
        assert!(!generated.contains(".hidden"));
        assert!(!nested.join(OUTPUT_FILE).exists());
        assert!(!hidden.join(OUTPUT_FILE).exists());
        assert_eq!(generated.matches("index.ron").count(), 0);

        let second = apply(&root, false);
        assert!(second.changed.is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn intermediate_indexes_are_written_in_every_ancestor_with_local_paths() {
        let root = temp_dir();
        let data_dir = root.join("category").join("deep").join("records");
        let sibling_dir = root.join("category").join("other");
        fs::create_dir_all(&data_dir).unwrap();
        fs::create_dir_all(&sibling_dir).unwrap();
        fs::write(
            data_dir.join("sample.csv"),
            "Index,Year,Genus,Species,Name,Lipid\n1,2025,Acer,Acer ginnala,A. ginnala,Neutral\n",
        )
        .unwrap();
        fs::write(
            sibling_dir.join("second.csv"),
            "Index,Year,Genus,Species,Name,Lipid\n2,2025,Acer,Acer rubrum,A. rubrum,Neutral\n",
        )
        .unwrap();

        let report = apply(&root, true);
        assert!(report.problems.is_empty(), "{:?}", report.problems);
        let root_index = fs::read_to_string(root.join(OUTPUT_FILE)).unwrap();
        let category_index = fs::read_to_string(root.join("category").join(OUTPUT_FILE)).unwrap();
        let deep_index = fs::read_to_string(root.join("category").join("deep").join(OUTPUT_FILE)).unwrap();
        let local_index = fs::read_to_string(data_dir.join(OUTPUT_FILE)).unwrap();
        assert!(root_index.contains("category/deep/records/sample.csv"));
        assert!(root_index.contains("category/other/second.csv"));
        assert!(category_index.contains("deep/records/sample.csv"));
        assert!(category_index.contains("other/second.csv"));
        assert!(deep_index.contains("records/sample.csv"));
        assert!(!deep_index.contains("other/second.csv"));
        assert!(local_index.contains("sample.csv"));
        assert!(!category_index.contains("category/deep/records/sample.csv"));
        assert!(!deep_index.contains("category/deep/records/sample.csv"));

        let second = apply(&root, true);
        assert!(second.changed.is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn no_csv_files_does_not_create_empty_index() {
        let root = temp_dir();
        fs::create_dir_all(&root).unwrap();
        let report = apply(&root, false);
        assert!(!root.join(OUTPUT_FILE).exists());
        assert!(report.problems.iter().any(|problem| {
            problem.message.contains("no CSV files found")
        }));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn hash_changes_when_file_bytes_change() {
        assert_ne!(hash_bytes(b"same"), hash_bytes(b"different"));
        assert_eq!(hash_bytes(b"same"), hash_bytes(b"same"));
    }
}

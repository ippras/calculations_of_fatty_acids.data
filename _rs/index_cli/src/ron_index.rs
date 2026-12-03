//! Единственный сводный index.ron для всех RON-файлов в дереве каталога.
//!
//! Записи содержат путь относительно корня, хеш исходных байтов и метаданные,
//! найденные в сегментах имени файла и в RON-содержимом.

use crate::problem::Problem;
use serde::Serialize;
use std::{
    collections::{hash_map::DefaultHasher, BTreeSet},
    fs,
    hash::{Hash, Hasher},
    path::Path,
};
use walkdir::WalkDir;

const OUTPUT_FILE: &str = "index.ron";
const RON_DIRECTORY: &str = "ron"; // используется только для запасного извлечения Genus из пути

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

/// Рекурсивно собирает все `.ron`-файлы из вложенных каталогов в `<root>/index.ron`.
/// Промежуточные индексы не создаются; готовый корневой `index.ron` не индексируется.
pub fn apply(root: &Path) -> IndexReport {
    let mut report = IndexReport::default();
    let mut entries = Vec::new();

    let walker = WalkDir::new(root).sort_by_file_name();

    for result in walker {
        let entry = match result {
            Ok(entry) => entry,
            Err(error) => {
                report.problems.push(Problem::error(
                    root.display().to_string(),
                    error.to_string(),
                ));
                continue;
            }
        };
        if !entry.file_type().is_file() {
            continue;
        }

        let path = entry.path();
        if path.file_name().and_then(|name| name.to_str()) == Some(OUTPUT_FILE)
            || path.extension().and_then(|extension| extension.to_str()) != Some("ron")
        {
            continue;
        }

        let Some(relative) = relative_path(root, path) else {
            report.problems.push(Problem::error(
                path.display().to_string(),
                "path is not valid UTF-8",
            ));
            continue;
        };
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                report.problems.push(Problem::error(
                    &relative,
                    format!("cannot read file: {error}"),
                ));
                continue;
            }
        };

        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let contents = std::str::from_utf8(&bytes).ok();
        let metadata = collect_metadata(file_name, &relative, contents);

        entries.push(IndexEntry {
            path: relative,
            hash: hash_bytes(&bytes),
            meta: metadata.into_iter().collect(),
        });
    }

    entries.sort_by(|left, right| left.path.cmp(&right.path));
    let index = CatalogIndex {
        version: 1,
        entries,
    };
    let expected = match ron::ser::to_string_pretty(&index, ron::ser::PrettyConfig::default()) {
        Ok(text) => format!("{text}\n"),
        Err(error) => {
            report.problems.push(Problem::error(
                OUTPUT_FILE,
                format!("cannot serialize RON index: {error}"),
            ));
            return report;
        }
    };
    write_index(&root.join(OUTPUT_FILE), &expected, &mut report);
    report
}

fn relative_path(root: &Path, path: &Path) -> Option<String> {
    path.strip_prefix(root)
        .ok()?
        .components()
        .map(|component| component.as_os_str().to_str())
        .collect::<Option<Vec<_>>>()
        .map(|parts| parts.join("/"))
}

fn genus_from_path(relative: &str) -> Option<&str> {
    let parts: Vec<&str> = relative.split('/').collect();
    let file_parent_count = parts.len().saturating_sub(1);
    let ron_position = parts[..file_parent_count]
        .iter()
        .rposition(|component| *component == RON_DIRECTORY)?;
    ron_position.checked_sub(1).map(|index| parts[index])
}

/// Содержимое `meta` имеет приоритет; имя файла и путь служат запасным источником.
/// Это важно, когда нормализованное значение в RON отличается регистром от имени файла.
fn collect_metadata(
    file_name: &str,
    relative: &str,
    contents: Option<&str>,
) -> Vec<(String, String)> {
    let mut fallback = BTreeSet::new();
    collect_filename_metadata(file_name, &mut fallback);
    if let Some(genus) = genus_from_path(relative) {
        fallback.insert(("Genus".to_owned(), genus.to_owned()));
    }

    let mut embedded = BTreeSet::new();
    if let Some(contents) = contents {
        collect_pair_metadata(contents, &mut embedded);
        if let Ok(value) = ron::from_str::<ron::Value>(contents) {
            collect_ron_metadata(&value, &mut embedded);
        }
    }

    let embedded_keys: BTreeSet<String> =
        embedded.iter().map(|(key, _)| key.clone()).collect();
    embedded.extend(
        fallback
            .into_iter()
            .filter(|(key, _)| !embedded_keys.contains(key)),
    );
    embedded.into_iter().collect()
}

/// Читает повторяющиеся сегменты вида `{Key=Value}` из имени `.ron`-файла.
fn collect_filename_metadata(file_name: &str, metadata: &mut BTreeSet<(String, String)>) {
    let stem = file_name.strip_suffix(".ron").unwrap_or(file_name);
    let mut remaining = stem;
    while let Some(open) = remaining.find('{') {
        remaining = &remaining[open + 1..];
        let Some(close) = remaining.find('}') else {
            break;
        };
        let field = &remaining[..close];
        if let Some((key, value)) = field.split_once('=') {
            let key = canonical_metadata_key(key.trim());
            let value = value.trim();
            if !key.is_empty() && !value.is_empty() {
                if key == "StereospecificNumbers" {
                    metadata.insert((key, value.replace(' ', "")));
                } else {
                    metadata.insert((key, value.to_owned()));
                }
            }
        }
        remaining = &remaining[close + 1..];
    }
}

/// Читает `meta: [("Author", "..."), ...]` отдельно от остального RON-файла.
/// Это позволяет сохранить метаданные даже тогда, когда полезная нагрузка содержит enum,
/// который `ron::Value` не может представить.
fn collect_pair_metadata(contents: &str, metadata: &mut BTreeSet<(String, String)>) {
    let mut cursor = 0;
    while cursor < contents.len() {
        let Some(offset) = contents[cursor..].find("meta") else {
            break;
        };
        let token_start = cursor + offset;
        let token_end = token_start + "meta".len();
        let before_is_boundary = token_start == 0
            || !contents.as_bytes()[token_start - 1].is_ascii_alphanumeric()
                && contents.as_bytes()[token_start - 1] != b'_';
        let after_is_boundary = token_end == contents.len()
            || !contents.as_bytes()[token_end].is_ascii_alphanumeric()
                && contents.as_bytes()[token_end] != b'_';
        if !before_is_boundary || !after_is_boundary {
            cursor = token_end;
            continue;
        }

        let mut value_start = token_end;
        while value_start < contents.len()
            && contents.as_bytes()[value_start].is_ascii_whitespace()
        {
            value_start += 1;
        }
        if value_start >= contents.len() || contents.as_bytes()[value_start] != b':' {
            cursor = token_end;
            continue;
        }
        value_start += 1;
        while value_start < contents.len()
            && contents.as_bytes()[value_start].is_ascii_whitespace()
        {
            value_start += 1;
        }
        if value_start >= contents.len() || contents.as_bytes()[value_start] != b'[' {
            cursor = value_start;
            continue;
        }

        let Some(value_end) = matching_square_bracket(contents, value_start) else {
            break;
        };
        if let Ok(pairs) =
            ron::from_str::<Vec<(String, String)>>(&contents[value_start..value_end])
        {
            for (key, value) in pairs {
                let key = canonical_metadata_key(&key);
                let value = if key == "StereospecificNumbers" {
                    value.replace(' ', "")
                } else {
                    value
                };
                if !key.is_empty() && !value.is_empty() {
                    metadata.insert((key, value));
                }
            }
        }
        cursor = value_end;
    }
}

fn matching_square_bracket(contents: &str, start: usize) -> Option<usize> {
    let bytes = contents.as_bytes();
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;

    for (index, byte) in bytes.iter().copied().enumerate().skip(start) {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'[' => depth += 1,
            b']' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(index + 1);
                }
            }
            _ => {}
        }
    }
    None
}

/// Извлекает одноимённые поля из произвольной RON-структуры, если они присутствуют.
/// Неподходящий для generic RON-представления файл всё равно индексируется по имени.
fn collect_ron_metadata(value: &ron::Value, metadata: &mut BTreeSet<(String, String)>) {
    match value {
        ron::Value::Map(map) => {
            for (key, child) in map.iter() {
                if let ron::Value::String(key) = key {
                    let canonical = canonical_metadata_key(key);
                    if is_metadata_key(&canonical) {
                        let values = metadata_values(child, canonical == "StereospecificNumbers");
                        for value in values {
                            metadata.insert((canonical.clone(), value));
                        }
                    }
                }
                collect_ron_metadata(child, metadata);
            }
        }
        ron::Value::Seq(values) => {
            if let [ron::Value::String(key), child] = values.as_slice() {
                let canonical = canonical_metadata_key(key);
                if is_metadata_key(&canonical) {
                    for value in metadata_values(child, canonical == "StereospecificNumbers") {
                        metadata.insert((canonical.clone(), value));
                    }
                }
            }
            for value in values {
                collect_ron_metadata(value, metadata);
            }
        }
        ron::Value::Option(Some(value)) => collect_ron_metadata(value, metadata),
        _ => {}
    }
}

fn metadata_values(value: &ron::Value, join_sequence: bool) -> Vec<String> {
    fn flatten(value: &ron::Value, values: &mut Vec<String>) {
        match value {
            ron::Value::String(value) => values.push(value.clone()),
            ron::Value::Number(value) => {
                // ron 0.12.x implements Serialize for Number, including all
                // integer widths; serialize it directly to avoid precision loss.
                if let Ok(rendered) = ron::to_string(value) {
                    values.push(rendered);
                }
            }
            ron::Value::Bool(value) => values.push(value.to_string()),
            ron::Value::Char(value) => values.push(value.to_string()),
            ron::Value::Seq(items) => {
                for item in items {
                    flatten(item, values);
                }
            }
            ron::Value::Option(Some(value)) => flatten(value, values),
            _ => {}
        }
    }

    let mut values = Vec::new();
    flatten(value, &mut values);
    if join_sequence && !values.is_empty() {
        vec![values.join(",")]
    } else {
        values
    }
}

fn canonical_metadata_key(key: &str) -> String {
    let compact: String = key
        .chars()
        .filter(|character| character.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect();
    match compact.as_str() {
        "author" | "authors" => "Author".to_owned(),
        "date" => "Date".to_owned(),
        "genus" => "Genus".to_owned(),
        "index" => "Index".to_owned(),
        "lipid" | "lipids" => "Lipids".to_owned(),
        "name" => "Name".to_owned(),
        "replication" => "Replication".to_owned(),
        "species" => "Species".to_owned(),
        "stereospecificnumber" | "stereospecificnumbers" => {
            "StereospecificNumbers".to_owned()
        }
        _ => key.trim().to_owned(),
    }
}

fn is_metadata_key(key: &str) -> bool {
    matches!(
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
    )
}

/// 64-bit хеш байтов файла. `DefaultHasher` используется одинаково для всех записей.
fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

fn write_index(path: &Path, expected: &str, report: &mut IndexReport) {
    match fs::read_to_string(path) {
        Ok(existing) if normalize(&existing) == normalize(expected) => return,
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            report.problems.push(Problem::error(
                OUTPUT_FILE,
                format!("cannot read existing index: {error}"),
            ));
            return;
        }
    }

    match fs::write(path, expected) {
        Ok(()) => report.changed.push(format!("{OUTPUT_FILE}: written")),
        Err(error) => report.problems.push(Problem::error(
            OUTPUT_FILE,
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

    #[test]
    fn filename_metadata_keeps_multiple_values_and_canonicalizes_keys() {
        let mut metadata = BTreeSet::new();
        collect_filename_metadata(
            "{Lipids=Neutral}{StereospecificNumbers=1, 2, 3}{Index=2736}{Name=A. Ginnala}{Date=2025-07-08}{Replication=1}.ron",
            &mut metadata,
        );
        assert!(metadata.contains(&("Lipids".to_owned(), "Neutral".to_owned())));
        assert!(metadata.contains(&(
            "StereospecificNumbers".to_owned(),
            "1,2,3".to_owned()
        )));
        assert!(metadata.contains(&("Index".to_owned(), "2736".to_owned())));
    }

    #[test]
    fn embedded_metadata_overrides_filename_and_keeps_repeated_authors() {
        let contents = r#"(meta: [("Author", "Giorgi Kazakov"), ("Author", "Roman Sidorov"), ("Name", "A. ginnala"), ("Species", "Acer ginnala")], data: [Double(Cis)])"#;
        let metadata = collect_metadata(
            "{Name=A. Ginnala}{Index=2736}.ron",
            "IPPRAS/Acer/ron/{Name=A. Ginnala}{Index=2736}.ron",
            Some(contents),
        );

        assert!(metadata.contains(&("Name".to_owned(), "A. ginnala".to_owned())));
        assert!(!metadata.contains(&("Name".to_owned(), "A. Ginnala".to_owned())));
        assert!(metadata.contains(&("Index".to_owned(), "2736".to_owned())));
        assert!(metadata.contains(&("Genus".to_owned(), "Acer".to_owned())));
        assert!(metadata.contains(&("Author".to_owned(), "Giorgi Kazakov".to_owned())));
        assert!(metadata.contains(&("Author".to_owned(), "Roman Sidorov".to_owned())));
    }

    #[test]
    fn pair_metadata_is_read_even_when_the_payload_has_enums() {
        let contents = r#"(meta: [("Author", "A. Author"), ("Species", "Acer ginnala")], data: [Double(Cis)])"#;
        let mut metadata = BTreeSet::new();
        collect_pair_metadata(contents, &mut metadata);
        assert!(metadata.contains(&("Author".to_owned(), "A. Author".to_owned())));
        assert!(metadata.contains(&("Species".to_owned(), "Acer ginnala".to_owned())));
    }

    #[test]
    fn embedded_ron_metadata_reads_struct_fields_and_pairs() {
        let value: ron::Value = ron::from_str(
            r#"(Author: ["A. Author", "B. Author"], Date: "2025-07-08", Index: 2736, Replication: 2, meta: [("Species", "Acer ginnala")])"#,
        )
        .unwrap();
        let mut metadata = BTreeSet::new();
        collect_ron_metadata(&value, &mut metadata);
        assert!(metadata.contains(&("Author".to_owned(), "A. Author".to_owned())));
        assert!(metadata.contains(&("Author".to_owned(), "B. Author".to_owned())));
        assert!(metadata.contains(&("Date".to_owned(), "2025-07-08".to_owned())));
        assert!(metadata.contains(&("Index".to_owned(), "2736".to_owned())));
        assert!(metadata.contains(&("Replication".to_owned(), "2".to_owned())));
        assert!(metadata.contains(&("Species".to_owned(), "Acer ginnala".to_owned())));
    }

    #[test]
    fn ron_number_metadata_preserves_wide_integers_and_floats() {
        let large_integer = "340282366920938463463374607431768211455";
        let integer: ron::Value = ron::from_str(large_integer).unwrap();
        let float: ron::Value = ron::from_str("1.25").unwrap();

        assert_eq!(metadata_values(&integer, false), vec![large_integer]);
        assert_eq!(metadata_values(&float, false), vec!["1.25"]);
    }

    #[test]
    fn path_genus_is_the_folder_above_ron() {
        assert_eq!(genus_from_path("IPPRAS/Acer/ron/file.ron"), Some("Acer"));
    }

    #[test]
    fn stable_within_process_hash_is_not_empty() {
        assert_ne!(hash_bytes(b"RON data"), 0);
        assert_eq!(hash_bytes(b"same"), hash_bytes(b"same"));
        assert_ne!(hash_bytes(b"same"), hash_bytes(b"different"));
    }

    #[test]
    fn recursively_indexes_ron_files_outside_ron_named_folders_to_root_only() {
        use std::{
            sync::atomic::{AtomicU64, Ordering},
            time::{SystemTime, UNIX_EPOCH},
        };

        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be after UNIX_EPOCH")
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "index-cli-ron-index-{}-{nonce}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let nested = root.join("category").join("deep").join("records");
        let hidden_nested = root.join(".hidden").join("inner");
        fs::create_dir_all(&nested).unwrap();
        fs::create_dir_all(&hidden_nested).unwrap();
        fs::write(
            nested.join("sample.ron"),
            r#"(meta: [("Author", "Test Author"), ("Index", "42")], data: [])"#,
        )
        .unwrap();
        fs::write(hidden_nested.join("hidden-sample.ron"), "() ").unwrap();

        let report = apply(&root);

        assert!(report.problems.is_empty(), "index generation reported problems");
        assert!(root.join(OUTPUT_FILE).is_file());
        assert!(!nested.join(OUTPUT_FILE).exists());
        assert!(!hidden_nested.join(OUTPUT_FILE).exists());
        let generated = fs::read_to_string(root.join(OUTPUT_FILE)).unwrap();
        assert!(generated.contains("category/deep/records/sample.ron"));
        assert!(generated.contains(".hidden/inner/hidden-sample.ron"));
        assert!(generated.contains("Test Author"));
        assert_eq!(generated.matches("index.ron").count(), 0);

        fs::remove_dir_all(&root).unwrap();
    }
}

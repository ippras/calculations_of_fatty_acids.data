//! Обход каталога: какие папки содержат csv и что в них лежит.

use crate::{index_md, problem::Problem};
use std::{
    collections::BTreeMap,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};
use walkdir::{DirEntry, WalkDir};

pub const CSV_EXTENSION: &str = "csv";
/// csv с таким началом имени (`_Wolff1998_Table1.csv`) — вспомогательные таблицы
/// (исходные данные статьи и т. п.): они не пресеты, не проверяются и не нужны
/// в INDEX.md.
pub const IGNORED_PREFIX: char = '_';

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub path: PathBuf,
    /// Путь относительно корня, разделитель всегда `/`
    pub relative: String,
    pub file_name: String,
}

/// Папка, в которой csv лежат непосредственно.
#[derive(Debug)]
pub struct Directory {
    pub path: PathBuf,
    /// Путь относительно корня; для самого корня — пустая строка
    pub relative: String,
    /// Имя папки: в INDEX.md это заголовок (`Álvarez‐Ortega1997`)
    pub name: String,
    pub csv_files: Vec<FileEntry>,
    /// Всё остальное, кроме сгенерированных индексов и скрытых файлов
    pub other_files: Vec<FileEntry>,
}

/// Находит все папки с csv под `root` (скрытые папки пропускаются). Порядок
/// детерминирован: по пути, внутри папки — по имени файла.
pub fn scan(root: &Path, problems: &mut Vec<Problem>) -> Vec<Directory> {
    let mut directories: BTreeMap<PathBuf, Directory> = BTreeMap::new();
    let walker = WalkDir::new(root)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|entry| entry.depth() == 0 || !is_hidden(entry));
    for result in walker {
        let dir_entry = match result {
            Ok(dir_entry) => dir_entry,
            Err(error) => {
                problems.push(Problem::error(root.display().to_string(), error.to_string()));
                continue;
            }
        };
        if !dir_entry.file_type().is_file() {
            continue;
        }
        let path = dir_entry.path();
        let Some(file_name) = path.file_name().and_then(OsStr::to_str) else {
            problems.push(Problem::error(
                path.display().to_string(),
                "path is not valid UTF-8",
            ));
            continue;
        };
        let Some(relative) = relative_path(root, path) else {
            problems.push(Problem::error(
                path.display().to_string(),
                "path is not valid UTF-8",
            ));
            continue;
        };
        let is_csv = path.extension().and_then(OsStr::to_str) == Some(CSV_EXTENSION);
        if (is_csv && file_name.starts_with(IGNORED_PREFIX))
            || matches!(file_name, index_md::FILE_NAME | "README.md" | "index.ron")
        {
            continue;
        }
        let parent = path.parent().unwrap_or(root).to_path_buf();
        let directory = directories
            .entry(parent.clone())
            .or_insert_with(|| new_directory(root, &parent));
        let file = FileEntry {
            path: path.to_path_buf(),
            relative,
            file_name: file_name.to_owned(),
        };
        if is_csv {
            directory.csv_files.push(file);
        } else {
            directory.other_files.push(file);
        }
    }
    directories
        .into_values()
        .filter(|directory| !directory.csv_files.is_empty())
        .collect()
}

fn new_directory(root: &Path, path: &Path) -> Directory {
    Directory {
        path: path.to_path_buf(),
        relative: relative_path(root, path).unwrap_or_default(),
        name: directory_name(path),
        csv_files: Vec::new(),
        other_files: Vec::new(),
    }
}

/// Имя папки. У `.` имени нет, поэтому берём его у абсолютного пути.
fn directory_name(path: &Path) -> String {
    let name_of =
        |candidate: &Path| candidate.file_name().and_then(OsStr::to_str).map(str::to_owned);
    name_of(path)
        .or_else(|| fs::canonicalize(path).ok().and_then(|absolute| name_of(&absolute)))
        .unwrap_or_default()
}

fn is_hidden(entry: &DirEntry) -> bool {
    entry
        .file_name()
        .to_str()
        .is_some_and(|name| name.starts_with('.'))
}

/// Путь относительно корня, разделитель всегда `/`.
fn relative_path(root: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    relative
        .components()
        .map(|component| component.as_os_str().to_str())
        .collect::<Option<Vec<_>>>()
        .map(|parts| parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths_use_slashes() {
        let root = Path::new("data");
        assert_eq!(
            relative_path(root, &root.join("A").join("b.csv")).as_deref(),
            Some("A/b.csv")
        );
        assert_eq!(relative_path(root, root).as_deref(), Some(""));
    }
}

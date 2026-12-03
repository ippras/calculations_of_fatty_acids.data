//! Полная проверка каталога: все папки с csv, все файлы в них.

use crate::{
    catalog,
    check::{self, Summary},
    directory,
    problem::{self, Problem},
    table::Table,
};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Результат проверки одной папки с csv.
pub struct CheckedDirectory {
    pub path: PathBuf,
    pub relative: String,
    pub name: String,
    /// Общий DOI папки, если все строки содержат один и тот же DOI (ссылка в README.md)
    pub doi: Option<String>,
    pub summaries: Vec<Summary>,
    pub has_errors: bool,
}

pub struct Outcome {
    pub directories: Vec<CheckedDirectory>,
    pub problems: Vec<Problem>,
    pub file_count: usize,
}

/// Проверяет всё под `root`. Файлы не меняются.
pub fn run(root: &Path, tolerance: f64) -> Outcome {
    let mut problems = Vec::new();
    let directories = catalog::scan(root, &mut problems);
    let mut checked = Vec::new();
    let mut file_count = 0;

    for directory in directories {
        let mut directory_problems = Vec::new();
        let mut summaries = Vec::new();

        for file in &directory.csv_files {
            file_count += 1;
            let text = match fs::read_to_string(&file.path) {
                Ok(text) => text,
                Err(error) => {
                    directory_problems.push(Problem::error(
                        &file.relative,
                        format!("cannot read file: {error}"),
                    ));
                    continue;
                }
            };
            let table = match Table::parse(&text) {
                Ok(table) => table,
                Err(message) => {
                    directory_problems.push(Problem::error(
                        &file.relative,
                        format!("cannot parse csv: {message}"),
                    ));
                    continue;
                }
            };
            let report = check::check_file(&file.relative, &file.file_name, &table, tolerance);
            directory_problems.extend(report.problems);
            summaries.extend(report.summary);
        }

        let label = if directory.relative.is_empty() {
            ".".to_owned()
        } else {
            directory.relative.clone()
        };
        directory_problems.extend(directory::check_directory(
            &label,
            &directory.name,
            &summaries,
            &directory.other_files,
        ));

        let doi = directory::common_doi(&summaries).map(str::to_owned);
        let has_errors = problem::has_errors(&directory_problems);
        problems.extend(directory_problems);
        checked.push(CheckedDirectory {
            path: directory.path,
            relative: directory.relative,
            name: directory.name,
            doi,
            summaries,
            has_errors,
        });
    }

    Outcome {
        directories: checked,
        problems,
        file_count,
    }
}

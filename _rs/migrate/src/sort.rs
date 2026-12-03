//! Сортировка содержимого CSV.
//!
//! Каждая разновидность сортировки — отдельное преобразование `Table`, а обход
//! файлов и безопасная запись общие. Поэтому будущая сортировка строк сможет
//! использовать `apply_tables` без копирования файловой инфраструктуры.

use crate::{
    catalog::{self, FileEntry},
    columns,
    fix,
    problem::Problem,
    table::Table,
};
use std::{fs, path::Path};

#[derive(Default)]
pub struct SortReport {
    pub changed: Vec<String>,
    pub problems: Vec<Problem>,
}

/// Переставляет колонки CSV в порядке `columns::SORT_ORDER`.
/// Отсутствующие необязательные колонки не создаются; неизвестные колонки
/// сохраняются в исходном взаимном порядке после стандартных колонок.
pub fn apply_columns(root: &Path) -> SortReport {
    apply_tables(root, "sort columns", sort_columns)
}

/// Общий проход для преобразований-сортировок. Следующая сортировка строк
/// должна передать сюда собственную функцию преобразования `Table`.
fn apply_tables(
    root: &Path,
    operation: &str,
    transform: fn(&mut Table) -> Result<bool, String>,
) -> SortReport {
    let mut report = SortReport::default();
    for directory in catalog::scan(root, &mut report.problems) {
        for file in &directory.csv_files {
            apply_to_file(file, operation, transform, &mut report);
        }
    }
    report
}

fn apply_to_file(
    file: &FileEntry,
    operation: &str,
    transform: fn(&mut Table) -> Result<bool, String>,
    report: &mut SortReport,
) {
    let text = match fs::read_to_string(&file.path) {
        Ok(text) => text,
        Err(error) => {
            report.problems.push(Problem::error(
                &file.relative,
                format!("cannot read file: {error}"),
            ));
            return;
        }
    };
    let mut table = match Table::parse(&text) {
        Ok(table) => table,
        Err(error) => {
            report.problems.push(Problem::error(
                &file.relative,
                format!("cannot {operation}: {error}"),
            ));
            return;
        }
    };

    match transform(&mut table) {
        Ok(false) => {}
        Ok(true) => match fix::write_table(&file.path, &table) {
            Ok(()) => report.changed.push(file.relative.clone()),
            Err(error) => report.problems.push(Problem::error(
                &file.relative,
                format!("cannot {operation}: {error}"),
            )),
        },
        Err(error) => report.problems.push(Problem::error(
            &file.relative,
            format!("cannot {operation}: {error}"),
        )),
    }
}

/// Меняет заголовок и ячейки каждой строки одной и той же перестановкой.
fn sort_columns(table: &mut Table) -> Result<bool, String> {
    let mut positions = Vec::with_capacity(table.header.len());

    // Известные колонки добавляются строго в стандартном порядке.
    for &column in columns::SORT_ORDER {
        let matches: Vec<usize> = table
            .header
            .iter()
            .enumerate()
            .filter_map(|(index, name)| (name.as_str() == column).then_some(index))
            .collect();
        if matches.len() > 1 {
            return Err(format!("column `{column}` occurs more than once"));
        }
        if let Some(&position) = matches.first() {
            positions.push(position);
        }
    }

    // Неизвестные (или будущие) колонки не удаляются: остаются в конце в том
    // порядке, в котором находились в исходном заголовке.
    for (position, name) in table.header.iter().enumerate() {
        if !columns::SORT_ORDER.contains(&name.as_str()) {
            positions.push(position);
        }
    }

    if positions.iter().copied().eq(0..table.header.len()) {
        return Ok(false);
    }

    table.header = positions
        .iter()
        .map(|&position| table.header[position].clone())
        .collect();
    for row in &mut table.rows {
        let reordered: Vec<String> = positions
            .iter()
            .map(|&position| row[position].clone())
            .collect();
        *row = reordered;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_columns_and_keeps_each_value_with_its_column() {
        let mut table = Table::parse(concat!(
            "Value,Group,Name,Year,Index,ID,Label\n",
            "0.5,sample,Oil,1997,2,\"(doi:Some(\"\"10.1/example\"\"))\",[]\n"
        ))
        .unwrap();

        assert!(sort_columns(&mut table).unwrap());
        assert_eq!(
            table.header,
            ["ID", "Index", "Year", "Name", "Label", "Value", "Group"]
        );
        assert_eq!(
            table.rows[0],
            [r#"(doi:Some("10.1/example"))"#, "2", "1997", "Oil", "[]", "0.5", "sample"]
        );
    }

    #[test]
    fn does_not_create_missing_optional_columns() {
        let mut table = Table::parse(concat!(
            "Value,Index,ID,Year\n",
            "1,1,\"(doi:Some(\"\"10.1/example\"\"))\",1997\n"
        ))
        .unwrap();

        assert!(sort_columns(&mut table).unwrap());
        assert_eq!(table.header, ["ID", "Index", "Year", "Value"]);
        assert_eq!(table.rows[0], [r#"(doi:Some("10.1/example"))"#, "1", "1997", "1"]);
        assert!(!table
            .header
            .iter()
            .any(|name| name == "Month" || name == "Day" || name == "Group"));
    }

    #[test]
    fn keeps_unknown_columns_after_standard_columns() {
        let mut table = Table::parse(concat!(
            "ExtraB,Value,ID,ExtraA,Index,Year\n",
            "b,1,\"(doi:Some(\"\"10.1/example\"\"))\",a,1,1997\n"
        ))
        .unwrap();

        sort_columns(&mut table).unwrap();
        assert_eq!(
            table.header,
            ["ID", "Index", "Year", "Value", "ExtraB", "ExtraA"]
        );
        assert_eq!(table.rows[0], [r#"(doi:Some("10.1/example"))"#, "1", "1997", "1", "b", "a"]);
    }

    #[test]
    fn sorts_required_id_area_and_retention_time_in_the_requested_default_order() {
        let mut table = Table::parse(concat!(
            "Value,RetentionTime,Name,Area,Index,Year,ID\n",
            "1,10 min,Oil,25,1,1997,\"(doi:Some(\"\"10.1/example\"\"))\"\n"
        ))
        .unwrap();

        assert!(sort_columns(&mut table).unwrap());
        assert_eq!(
            table.header,
            [
                "ID", "Index", "Year", "Name", "RetentionTime", "Area", "Value"
            ]
        );
        assert_eq!(
            table.rows[0],
            [r#"(doi:Some("10.1/example"))"#, "1", "1997", "Oil", "10 min", "25", "1"]
        );
    }

    #[test]
    fn duplicate_known_columns_are_rejected_without_mutation() {
        let mut table = Table::parse(concat!(
            "Index,ID,Index,Year\n",
            "1,\"(doi:Some(\"\"10.1/example\"\"))\",2,1997\n"
        ))
        .unwrap();
        let original = table.clone();

        assert_eq!(
            sort_columns(&mut table).unwrap_err(),
            "column `Index` occurs more than once"
        );
        assert_eq!(table, original);
    }

    #[test]
    fn sorting_is_idempotent() {
        let mut table = Table::parse(concat!(
            "Value,ID,Index,Year\n",
            "1,\"(doi:Some(\"\"10.1/example\"\"))\",1,1997\n"
        ))
        .unwrap();
        assert!(sort_columns(&mut table).unwrap());
        assert!(!sort_columns(&mut table).unwrap());
    }
}

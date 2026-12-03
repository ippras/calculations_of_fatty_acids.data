//! Исправление файлов (`--fix`). Меняются только вещи, где правильный ответ
//! однозначен:
//! * метка порядка байтов (BOM) в начале файла убирается;
//! * пробелы по краям ячеек срезаются;
//! * файл переименовывается в каноническое имя, построенное из данных
//!   (`{Lipid=..}{Id=..}{Id=..}{Index=..}{Name=..}.csv`); сегменты `Id` включаются
//!   для всех уникальных `internal.index` в файле.
//!
//! Всё остальное (суммы, `ID`, `Species`, колонки) — решения человека: их
//! проверка только сообщает.
//!
//! Файл переписывается, только если в нём что-то изменилось, с теми же
//! переводами строк; результат перед записью разбирается заново и сверяется с
//! ожидаемым, запись идёт через временный файл.

use crate::{
    catalog::{self, FileEntry},
    columns, file_name, id, lipid,
    problem::Problem,
    table::Table,
};
use std::{fs, io, path::Path};

#[derive(Default)]
pub struct FixReport {
    /// Что изменено: путь и пояснение
    pub changed: Vec<String>,
    pub problems: Vec<Problem>,
}

pub fn apply(root: &Path) -> FixReport {
    let mut report = FixReport::default();
    for directory in catalog::scan(root, &mut report.problems) {
        for file in &directory.csv_files {
            fix_file(file, &mut report);
        }
    }
    report
}

fn fix_file(file: &FileEntry, report: &mut FixReport) {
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
    // Файл, который не разбирается, чинить нечем: проверка сообщит об ошибке
    let Ok(mut table) = Table::parse(&text) else {
        return;
    };

    let mut actions = Vec::new();
    if table.has_byte_order_mark {
        actions.push("removed the byte order mark");
    }
    if table.trim_cells() {
        actions.push("trimmed whitespace");
    }
    if !actions.is_empty() {
        match write_table(&file.path, &table) {
            Ok(()) => report
                .changed
                .push(format!("{}: {}", file.relative, actions.join(", "))),
            Err(message) => {
                report
                    .problems
                    .push(Problem::error(&file.relative, message));
                return;
            }
        }
    }

    rename_to_canonical(file, &table, report);
}

/// Переименовывает файл, если по данным можно построить имя и оно другое.
fn rename_to_canonical(file: &FileEntry, table: &Table, report: &mut FixReport) {
    let Some(first_row) = table.rows.first() else {
        return;
    };
    let (Some(lipid_position), Some(index), Some(name)) = (
        table.column_position(columns::LIPID),
        table.constant_value(columns::INDEX),
        table.constant_value(columns::NAME),
    ) else {
        return;
    };
    let Some(lipid) = first_row
        .get(lipid_position)
        .and_then(|value| lipid::parse(value.trim()).ok())
        .map(|parsed| parsed.name.to_owned())
    else {
        return;
    };
    let parsed_ids = table
        .column_position(columns::ID)
        .into_iter()
        .flat_map(|position| table.rows.iter().filter_map(move |row| row.get(position)))
        .map(|value| id::parse(value))
        .collect::<Result<Vec<_>, _>>();
    let Ok(parsed_ids) = parsed_ids else {
        // Нельзя построить корректное имя из неразбираемых ID; `--check`
        // отдельно сообщит точную причину.
        return;
    };
    let internal_ids = id::file_indices(parsed_ids.iter());
    // Значение, которое нельзя записать в имя, проверка покажет сама
    let Ok(expected) = file_name::render(&lipid, &internal_ids, index, name) else {
        return;
    };
    if expected == file.file_name {
        return;
    }
    // На файловых системах без учёта регистра отличие только в регистре — это
    // тот же файл, а не занятое имя
    let only_case_differs = expected.to_lowercase() == file.file_name.to_lowercase();
    let target = file.path.with_file_name(&expected);
    if !only_case_differs && target.exists() {
        report.problems.push(Problem::error(
            &file.relative,
            format!("cannot rename to `{expected}`: a file with this name already exists"),
        ));
        return;
    }
    match fs::rename(&file.path, &target) {
        Ok(()) => report
            .changed
            .push(format!("{}: renamed to {expected}", file.relative)),
        Err(error) => report.problems.push(Problem::error(
            &file.relative,
            format!("cannot rename to `{expected}`: {error}"),
        )),
    }
}

pub(crate) fn write_table(path: &Path, table: &Table) -> Result<(), String> {
    let text = table.render()?;
    let reparsed = Table::parse(&text)?;
    if reparsed.header != table.header || reparsed.rows != table.rows {
        return Err("internal error: the rewritten file differs from the expected".to_owned());
    }
    write_atomically(path, &text).map_err(|error| format!("cannot write file: {error}"))
}

/// Сначала во временный файл, потом переименование: оборванная запись не
/// оставит наполовину записанный файл.
fn write_atomically(path: &Path, text: &str) -> io::Result<()> {
    let temporary = path.with_extension("csv.tmp");
    fs::write(&temporary, text)?;
    fs::rename(&temporary, path)
}

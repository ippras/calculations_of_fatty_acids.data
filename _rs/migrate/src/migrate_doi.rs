//! Временная миграция старой колонки `DOI` в поле `doi` структуры `ID`.
//!
//! Если в CSV уже есть `ID`, корректная структура сохраняется и объединяется с DOI.
//! Конфликтующий DOI в существующем `ID` не перезаписывается. Старые строковые
//! internal ID без отдельного числового индекса автоматически не преобразуются.

use crate::{
    catalog::{self, FileEntry},
    check,
    fix,
    id,
    problem::Problem,
    table::Table,
};
use std::{collections::BTreeSet, fs, path::Path};

const OLD_DOI_COLUMN: &str = "DOI";

#[derive(Default)]
pub struct MigrationReport {
    pub changed: Vec<String>,
    pub problems: Vec<Problem>,
}

pub fn apply(root: &Path) -> MigrationReport {
    let mut report = MigrationReport::default();
    for directory in catalog::scan(root, &mut report.problems) {
        for file in &directory.csv_files {
            migrate_file(file, &mut report);
        }
    }
    report
}

fn migrate_file(file: &FileEntry, report: &mut MigrationReport) {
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
                format!("cannot parse CSV: {error}"),
            ));
            return;
        }
    };

    match migrate_table(&mut table) {
        Ok(false) => {}
        Ok(true) => match fix::write_table(&file.path, &table) {
            Ok(()) => report.changed.push(file.relative.clone()),
            Err(error) => report.problems.push(Problem::error(
                &file.relative,
                format!("cannot migrate DOI: {error}"),
            )),
        },
        Err(error) => report.problems.push(Problem::error(
            &file.relative,
            format!("cannot migrate DOI: {error}"),
        )),
    }
}

/// Returns `true` when the table was changed. The input is untouched on error.
fn migrate_table(table: &mut Table) -> Result<bool, String> {
    let doi_positions: Vec<usize> = table
        .header
        .iter()
        .enumerate()
        .filter_map(|(position, name)| (name == OLD_DOI_COLUMN).then_some(position))
        .collect();
    let id_positions: Vec<usize> = table
        .header
        .iter()
        .enumerate()
        .filter_map(|(position, name)| (name == "ID").then_some(position))
        .collect();

    let doi_position = match doi_positions.as_slice() {
        [] => return Ok(false),
        [position] => *position,
        _ => return Err("column `DOI` occurs more than once".to_owned()),
    };
    let id_position = match id_positions.as_slice() {
        [] => None,
        [position] => Some(*position),
        _ => return Err("column `ID` occurs more than once".to_owned()),
    };
    if table.rows.is_empty() {
        return Err("the file has no data rows".to_owned());
    }

    let doi_values: BTreeSet<&str> = table
        .rows
        .iter()
        .map(|row| row[doi_position].trim())
        .collect();
    if doi_values.len() != 1 || doi_values.contains("") {
        return Err(format!(
            "legacy `DOI` must have one non-empty value per file, found {}",
            crate::text::quote_list(doi_values.iter().copied())
        ));
    }
    let doi_value = *doi_values.iter().next().expect("one DOI value was checked");
    if !check::is_valid_doi(doi_value) {
        return Err(format!("`DOI` does not look like `10.1234/suffix`: `{doi_value}`"));
    }
    let target_position = id_position.unwrap_or(doi_position);
    let migrated_ids: Vec<String> = table
        .rows
        .iter()
        .enumerate()
        .map(|(row_index, row)| {
            let existing = id_position
                .map(|position| row[position].trim())
                .unwrap_or("");
            let mut identifier = if existing.is_empty() || existing == doi_value {
                id::Parsed::default()
            } else {
                id::parse(existing).map_err(|error| {
                    format!(
                        "cannot migrate legacy `ID` at row {}: {error}; internal IDs now require both a source `name` and numeric `index`",
                        row_index + 2
                    )
                })?
            };
            if let Some(existing_doi) = identifier.doi.as_deref() {
                if existing_doi != doi_value {
                    return Err(format!(
                        "column `ID` contains DOI `{existing_doi}` conflicting with legacy `DOI` at row {}; refusing to overwrite it",
                        row_index + 2
                    ));
                }
            }
            identifier.doi = Some(doi_value.to_owned());
            Ok(identifier.render())
        })
        .collect::<Result<_, _>>()?;
    for (row, migrated_id) in table.rows.iter_mut().zip(migrated_ids) {
        row[target_position] = migrated_id;
    }
    let output_id_position = if let Some(position) = id_position {
        table.header.remove(doi_position);
        for row in &mut table.rows {
            row.remove(doi_position);
        }
        if position > doi_position {
            position - 1
        } else {
            position
        }
    } else {
        table.header[doi_position] = "ID".to_owned();
        doi_position
    };

    // `ID` — первая колонка канонической схемы, даже если исходный DOI
    // или уже существующий столбец ID находились дальше в заголовке.
    if output_id_position != 0 {
        let name = table.header.remove(output_id_position);
        table.header.insert(0, name);
        for row in &mut table.rows {
            let value = row.remove(output_id_position);
            row.insert(0, value);
        }
    }

    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renames_doi_and_serializes_it_as_ron() {
        let mut table = Table::parse("DOI,Index,Value\n10.1234/example,1,1\n").unwrap();
        assert!(migrate_table(&mut table).unwrap());
        assert_eq!(table.header, ["ID", "Index", "Value"]);
        assert_eq!(table.rows[0][0], r#"(doi:"10.1234/example")"#);
    }

    #[test]
    fn fills_an_empty_id_column_and_removes_doi() {
        let mut table = Table::parse("ID,DOI,Index\n,10.1234/example,1\n,10.1234/example,1\n").unwrap();
        assert!(migrate_table(&mut table).unwrap());
        assert_eq!(table.header, ["ID", "Index"]);
        assert_eq!(table.rows[1][0], r#"(doi:"10.1234/example")"#);
    }

    #[test]
    fn keeps_an_existing_id_column_when_it_follows_doi() {
        let mut table = Table::parse(
            "DOI,Index,ID\n10.1234/example,1,\n10.1234/example,1,\n",
        )
        .unwrap();
        assert!(migrate_table(&mut table).unwrap());
        assert_eq!(table.header, ["ID", "Index"]);
        assert_eq!(table.rows[0][0], r#"(doi:"10.1234/example")"#);
        assert_eq!(table.rows[1][0], r#"(doi:"10.1234/example")"#);
    }

    #[test]
    fn converts_a_legacy_id_when_it_already_matches_the_old_doi_text() {
        let mut table = Table::parse(
            "ID,DOI,Index\n10.1234/example,10.1234/example,1\n",
        )
        .unwrap();
        assert!(migrate_table(&mut table).unwrap());
        assert_eq!(table.header, ["ID", "Index"]);
        assert_eq!(table.rows[0][0], r#"(doi:"10.1234/example")"#);
    }

    #[test]
    fn preserves_an_existing_internal_id_and_adds_doi() {
        let mut table = Table::parse(
            "ID,DOI,Index\n\"(internal:(name:\"\"Lab\"\",index:980))\",10.1234/example,1\n",
        )
        .unwrap();
        assert!(migrate_table(&mut table).unwrap());
        assert_eq!(
            table.rows[0][0],
            r#"(internal:(name:"Lab",index:980),doi:"10.1234/example")"#
        );
    }

    #[test]
    fn preserves_different_internal_ids_in_different_rows() {
        let mut table = Table::parse(
            "ID,DOI,Index\n\"(internal:(name:\"\"Lab\"\",index:980))\",10.1234/example,1\n\"(internal:(name:\"\"Lab\"\",index:981))\",10.1234/example,1\n",
        )
        .unwrap();
        assert!(migrate_table(&mut table).unwrap());
        assert_eq!(
            table.rows[0][0],
            r#"(internal:(name:"Lab",index:980),doi:"10.1234/example")"#
        );
        assert_eq!(
            table.rows[1][0],
            r#"(internal:(name:"Lab",index:981),doi:"10.1234/example")"#
        );
    }

    #[test]
    fn refuses_to_overwrite_a_different_existing_doi() {
        let mut table = Table::parse(
            "ID,DOI,Index\n\"(doi:Some(\"\"10.1234/old\"\"))\",10.1234/example,1\n",
        )
        .unwrap();
        let before = table.clone();
        assert!(migrate_table(&mut table).is_err());
        assert_eq!(table, before);
    }

    #[test]
    fn refuses_different_dois_in_one_file() {
        let mut table = Table::parse("DOI,Index\n10.1234/a,1\n10.1234/b,1\n").unwrap();
        assert!(migrate_table(&mut table).is_err());
        assert_eq!(table.header, ["DOI", "Index"]);
    }

    #[test]
    fn skips_files_without_old_doi_column() {
        let mut table = Table::parse("ID,Index\n\"Internal(\"\"lab-1\"\")\",1\n").unwrap();
        assert!(!migrate_table(&mut table).unwrap());
    }
}

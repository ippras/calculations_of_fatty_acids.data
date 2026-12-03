//! Временная миграция старого CSV-формата к текущей схеме.
//!
//! Старый `Date` раскладывается на `Year`, `Month`, `Day`; `Genus`, `Species` и
//! `Label` становятся RON-массивами; старая RON-карта в `FattyAcid` преобразуется
//! в список текущих структур `fatty_acid::FattyAcid`.
//! Старое `Lipids=Neutral` означает `Triacylglycerol`. Если есть `Value`, он
//! переводится из процентов; иначе `Value` рассчитывается из `Area` с нормализацией
//! внутри каждого набора sn-позиций.
//! Колонка `Group` не создаётся.

use crate::{
    catalog::{self, FileEntry},
    columns, fatty_acid, file_name, fix, lipid,
    problem::Problem,
    table::Table,
};
use serde::Deserialize;
use std::{collections::HashMap, fs, path::Path};

const LEGACY_COLUMNS: &[&str] = &[
    "DOI",
    "Date",
    "Genus",
    "Index",
    "Lipids",
    "Name",
    "Species",
    "StereospecificNumbers",
    "Label",
    "FattyAcid",
];

#[derive(Default)]
pub struct MigrationReport {
    pub changed: Vec<String>,
    pub problems: Vec<Problem>,
}

struct MigratedTable {
    table: Table,
    target_file_name: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyFattyAcid {
    #[serde(rename = "Carbon")]
    carbon: u8,
    #[serde(rename = "Indices")]
    indices: Vec<LegacyIndex>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyIndex {
    #[serde(rename = "Index")]
    index: u8,
    #[serde(rename = "Triple")]
    triple: bool,
    #[serde(rename = "Parity")]
    parity: bool,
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
    let table = match Table::parse(&text) {
        Ok(table) => table,
        Err(error) => {
            report.problems.push(Problem::error(
                &file.relative,
                format!("cannot parse csv: {error}"),
            ));
            return;
        }
    };

    // Не затрагиваем уже мигрированные и посторонние CSV.
    if !table.header.iter().any(|column| {
        matches!(column.as_str(), "Date" | "Lipids" | "StereospecificNumbers")
    }) {
        return;
    }

    let migrated = match migrate_table(&table) {
        Ok(migrated) => migrated,
        Err(error) => {
            report.problems.push(Problem::error(
                &file.relative,
                format!("cannot migrate legacy CSV: {error}"),
            ));
            return;
        }
    };

    let target_path = file.path.with_file_name(&migrated.target_file_name);
    if target_path != file.path && target_path.exists() {
        report.problems.push(Problem::error(
            &file.relative,
            format!(
                "cannot rename to `{}`: a file with this name already exists",
                migrated.target_file_name
            ),
        ));
        return;
    }

    if let Err(error) = fix::write_table(&file.path, &migrated.table) {
        report.problems.push(Problem::error(
            &file.relative,
            format!("cannot write migrated CSV: {error}"),
        ));
        return;
    }

    if target_path != file.path {
        if let Err(error) = fs::rename(&file.path, &target_path) {
            report.problems.push(Problem::error(
                &file.relative,
                format!(
                    "CSV was converted, but cannot rename it to `{}`: {error}",
                    migrated.target_file_name
                ),
            ));
            return;
        }
        report.changed.push(format!(
            "{} -> {}",
            file.relative, migrated.target_file_name
        ));
    } else {
        report.changed.push(file.relative.clone());
    }
}

/// Конвертирует целую таблицу в памяти. При ошибке исходная таблица не меняется.
fn migrate_table(table: &Table) -> Result<MigratedTable, String> {
    let positions = LegacyPositions::from_header(&table.header)?;
    if table.rows.is_empty() {
        return Err("the file has no data rows".to_owned());
    }

    let legacy_doi = positions
        .doi
        .map(|position| constant_value(table, position, "DOI"))
        .transpose()?;
    let id_values = convert_legacy_ids(table, positions.id, legacy_doi.as_deref())?;
    let parsed_ids = id_values
        .iter()
        .map(|value| crate::id::parse(value))
        .collect::<Result<Vec<_>, _>>()?;
    let internal_ids = crate::id::file_indices(parsed_ids.iter());
    let date = constant_value(table, positions.date, "Date")?;
    let genus = constant_value(table, positions.genus, "Genus")?;
    let index = constant_value(table, positions.index, "Index")?;
    let old_lipid = constant_value(table, positions.lipids, "Lipids")?;
    let name = constant_value(table, positions.name, "Name")?;
    let species = constant_value(table, positions.species, "Species")?;

    for (column, value) in [
        ("Genus", genus.as_str()),
        ("Index", index.as_str()),
        ("Lipids", old_lipid.as_str()),
        ("Name", name.as_str()),
        ("Species", species.as_str()),
    ] {
        if value.is_empty() {
            return Err(format!("column `{column}` is empty"));
        }
    }

    let (year, month, day) = parse_date(&date)?;
    if !crate::index::is_valid(&index) {
        return Err(format!(
            "`Index` must be a dot-separated sequence of numbers, got `{index}`"
        ));
    }

    let genus_ron = ron::to_string(&vec![genus]).map_err(|error| error.to_string())?;
    let species_ron = ron::to_string(&vec![species]).map_err(|error| error.to_string())?;
    let base_lipid = if old_lipid == lipid::NEUTRAL {
        lipid::TRIACYLGLYCEROL
    } else {
        old_lipid.as_str()
    };

    // Сначала разбираем позиции всех строк. Они определяют независимые группы
    // нормализации `Area`: площади разных sn-наборов нельзя смешивать.
    let stereospecific_by_row: Vec<Option<Vec<u8>>> = table
        .rows
        .iter()
        .enumerate()
        .map(|(row_index, row)| {
            let spreadsheet_row = row_index + 2;
            let stereospecific_text = positions.stereospecific_numbers.map(|position| cell(row, position).trim()).unwrap_or_default();
            if old_lipid == lipid::NEUTRAL {
                parse_stereospecific_numbers(stereospecific_text)
                    .map(Some)
                    .map_err(|error| {
                        format!(
                            "invalid `StereospecificNumbers` at row {spreadsheet_row}: {error}"
                        )
                    })
            } else if !stereospecific_text.is_empty() {
                Err(format!(
                    "`StereospecificNumbers` at row {spreadsheet_row} is only supported when `Lipids` is `Neutral`"
                ))
            } else {
                Ok(None)
            }
        })
        .collect::<Result<_, _>>()?;

    // Если старого Value нет, вычисляем его из Area отдельно для каждого
    // набора стереоспецифических позиций. Сумма Value такой группы равна
    // количеству её позиций, как и для прежнего процентного формата.
    let normalized_area_values = if positions.value.is_none() {
        let area_position = positions.area.ok_or_else(|| {
            "missing `Value`: either legacy `Value` or `Area` is required".to_owned()
        })?;
        Some(normalize_area_values(
            table,
            area_position,
            &stereospecific_by_row,
        )?)
    } else {
        None
    };

    let mut output_header: Vec<String> = columns::expected_header()
        .into_iter()
        .map(str::to_owned)
        .collect();
    if positions.retention_time.is_some() {
        let value_index = output_header
            .iter()
            .position(|column| column.as_str() == columns::VALUE)
            .expect("the expected CSV header contains Value");
        output_header.insert(value_index, columns::RETENTION_TIME.to_owned());
    }
    if positions.area.is_some() {
        let value_index = output_header
            .iter()
            .position(|column| column.as_str() == columns::VALUE)
            .expect("the expected CSV header contains Value");
        output_header.insert(value_index, columns::AREA.to_owned());
    }
    output_header.extend(
        positions
            .extra
            .iter()
            .map(|&position| table.header[position].clone()),
    );

    let mut rows = Vec::with_capacity(table.rows.len());
    for (row_index, row) in table.rows.iter().enumerate() {
        let spreadsheet_row = row_index + 2;
        let stereospecific_numbers = stereospecific_by_row[row_index].clone();

        let converted_lipid = match &stereospecific_numbers {
            Some(numbers) => lipid::render_triacylglycerol(numbers),
            None => base_lipid.to_owned(),
        };

        let old_label = cell(row, positions.label).trim();
        let old_fatty_acid = cell(row, positions.fatty_acid).trim();
        let converted_fatty_acid = convert_fatty_acid(old_fatty_acid).map_err(|error| {
            format!("invalid `FattyAcid` at row {spreadsheet_row}: {error}")
        })?;
        let converted_label = if old_label.is_empty() {
            String::new()
        } else {
            ron::to_string(&vec![old_label.to_owned()]).map_err(|error| error.to_string())?
        };
        if old_fatty_acid.is_empty() != old_label.is_empty() {
            return Err(format!(
                "`Label` and `FattyAcid` must both be empty or both be filled at row {spreadsheet_row}"
            ));
        }

        let multiplier = stereospecific_numbers
            .as_ref()
            .map(Vec::len)
            .unwrap_or(1);
        let value = if let Some(value_position) = positions.value {
            let value_text = cell(row, value_position).trim();
            if value_text.is_empty() || value_text == columns::TRACE_VALUE {
                value_text.to_owned()
            } else {
                scale_percent(value_text, multiplier).map_err(|error| {
                    format!("invalid `Value` at row {spreadsheet_row} (`{value_text}`): {error}")
                })?
            }
        } else {
            normalized_area_values
                .as_ref()
                .expect("Area values are normalized when Value is absent")[row_index]
                .clone()
        };

        let mut migrated_row = Vec::with_capacity(output_header.len());
        migrated_row.push(id_values[row_index].clone());
        migrated_row.extend([
            index.clone(),
            year.clone(),
            month.clone(),
            day.clone(),
            genus_ron.clone(),
            species_ron.clone(),
            name.clone(),
            converted_lipid,
            positions
                .method
                .map(|position| cell(row, position).to_owned())
                .unwrap_or_else(crate::method::experimental),
            converted_label,
            converted_fatty_acid,
            value,
        ]);
        // RetentionTime и Area сохраняются в штатных местах перед Value.
        if let Some(position) = positions.retention_time {
            let insert_at = output_header
                .iter()
                .position(|column| column.as_str() == columns::RETENTION_TIME)
                .expect("RetentionTime is present in the output header");
            migrated_row.insert(insert_at, cell(row, position).to_owned());
        }
        if let Some(position) = positions.area {
            let insert_at = output_header
                .iter()
                .position(|column| column.as_str() == columns::AREA)
                .expect("Area is present in the output header");
            migrated_row.insert(insert_at, cell(row, position).to_owned());
        }
        migrated_row.extend(
            positions
                .extra
                .iter()
                .map(|&position| cell(row, position).to_owned()),
        );
        rows.push(migrated_row);
    }

    let target_file_name = file_name::render(base_lipid, &internal_ids, &index, &name)?;
    Ok(MigratedTable {
        table: Table {
            header: output_header,
            rows,
            line_ending: table.line_ending,
            has_byte_order_mark: false,
        },
        target_file_name,
    })
}

/// Преобразует старые поля в новую структуру `ID`.
/// Старый `DOI` переносится в `doi`; уже структурированный `ID` сохраняется.
/// Строковый старый ID не содержит нового обязательного числового индекса и
/// поэтому требует отдельной ручной миграции, вместо выдумывания значения.
fn convert_legacy_ids(
    table: &Table,
    old_id_position: Option<usize>,
    legacy_doi: Option<&str>,
) -> Result<Vec<String>, String> {
    let old_ids: Vec<&str> = old_id_position
        .map(|position| table.rows.iter().map(|row| row[position].trim()).collect())
        .unwrap_or_default();

    if let Some(doi) = legacy_doi {
        if !crate::check::is_valid_doi(doi) {
            return Err(format!("`DOI` does not look like `10.1234/suffix`: `{doi}`"));
        }

        let values: Vec<&str> = if old_id_position.is_some() {
            old_ids.clone()
        } else {
            vec![""; table.rows.len()]
        };
        return values
            .iter()
            .enumerate()
            .map(|(row_index, value)| {
                let mut identifier = if value.is_empty() || *value == doi {
                    crate::id::Parsed::default()
                } else {
                    crate::id::parse(value).map_err(|error| {
                        format!(
                            "legacy `ID` at row {} cannot be migrated automatically: {error}; internal IDs now require both a source `name` and numeric `index`",
                            row_index + 2
                        )
                    })?
                };
                if let Some(existing_doi) = identifier.doi.as_deref() {
                    if existing_doi != doi {
                        return Err(format!(
                            "legacy `ID` at row {} contains DOI `{existing_doi}`, which conflicts with `{doi}`",
                            row_index + 2
                        ));
                    }
                }
                identifier.doi = Some(doi.to_owned());
                Ok(identifier.render())
            })
            .collect();
    }

    if old_id_position.is_none()
        || old_ids.is_empty()
        || old_ids.iter().any(|value| value.is_empty())
    {
        return Err("cannot create the required `ID`: the legacy file has neither a usable `DOI` nor a non-empty `ID` in every row".to_owned());
    }

    // В новой схеме каждый ID должен быть структурой. Старые произвольные
    // строки нельзя восстановить без отдельных `internal.name` и `internal.index`.
    old_ids
        .into_iter()
        .enumerate()
        .map(|(row_index, value)| {
            let identifier = crate::id::parse(value).map_err(|error| {
                format!(
                    "legacy `ID` at row {} cannot be migrated automatically: {error}; internal IDs now require both a source `name` and numeric `index`",
                    row_index + 2
                )
            })?;
            Ok(identifier.render())
        })
        .collect()
}

struct LegacyPositions {
    doi: Option<usize>,
    date: usize,
    genus: usize,
    index: usize,
    lipids: usize,
    name: usize,
    species: usize,
    stereospecific_numbers: Option<usize>,
    label: usize,
    fatty_acid: usize,
    value: Option<usize>,
    area: Option<usize>,
    id: Option<usize>,
    retention_time: Option<usize>,
    /// `Method` уже относится к целевой схеме, поэтому сохраняется в своей
    /// канонической позиции, если присутствует во входном CSV.
    method: Option<usize>,
    /// Все остальные дополнительные колонки переносятся в конец без изменений.
    extra: Vec<usize>,
}

impl LegacyPositions {
    fn from_header(header: &[String]) -> Result<Self, String> {
        let find = |name: &str| -> Result<usize, String> {
            let matches: Vec<usize> = header
                .iter()
                .enumerate()
                .filter_map(|(position, column)| (column.as_str() == name).then_some(position))
                .collect();
            match matches.as_slice() {
                [position] => Ok(*position),
                [] => Err(format!("missing legacy column `{name}`")),
                _ => Err(format!("legacy column `{name}` occurs more than once")),
            }
        };
        let optional = |name: &str| -> Result<Option<usize>, String> {
            let matches: Vec<usize> = header
                .iter()
                .enumerate()
                .filter_map(|(position, column)| (column.as_str() == name).then_some(position))
                .collect();
            match matches.as_slice() {
                [] => Ok(None),
                [position] => Ok(Some(*position)),
                _ => Err(format!("legacy column `{name}` occurs more than once")),
            }
        };
        let method = optional(columns::METHOD)?;
        let value = optional(columns::VALUE)?;
        let area = optional(columns::AREA)?;
        let id = optional(columns::ID)?;
        let retention_time = optional(columns::RETENTION_TIME)?;
        if value.is_none() && area.is_none() {
            return Err("missing legacy column `Value` (or `Area` to derive it)".to_owned());
        }
        let extra = header
            .iter()
            .enumerate()
            .filter_map(|(position, column)| {
                let known = LEGACY_COLUMNS.contains(&column.as_str())
                    || [
                        columns::METHOD,
                        columns::VALUE,
                        columns::AREA,
                        columns::ID,
                        columns::RETENTION_TIME,
                    ]
                    .contains(&column.as_str());
                (!known).then_some(position)
            })
            .collect();
        Ok(Self {
            doi: optional("DOI")?,
            date: find("Date")?,
            genus: find("Genus")?,
            index: find("Index")?,
            lipids: find("Lipids")?,
            name: find("Name")?,
            species: find("Species")?,
            stereospecific_numbers: optional("StereospecificNumbers")?,
            label: find("Label")?,
            fatty_acid: find("FattyAcid")?,
            value,
            area,
            id,
            retention_time,
            method,
            extra,
        })
    }
}

/// Нормализует `Area` отдельно для каждого набора sn-позиций.
/// Для набора из N позиций сумма полученных `Value` равна N.
fn normalize_area_values(
    table: &Table,
    area_position: usize,
    position_groups: &[Option<Vec<u8>>],
) -> Result<Vec<String>, String> {
    let mut areas = Vec::with_capacity(table.rows.len());
    let mut sums: HashMap<Option<Vec<u8>>, f64> = HashMap::new();

    for (row_index, row) in table.rows.iter().enumerate() {
        let spreadsheet_row = row_index + 2;
        let area_text = cell(row, area_position).trim();
        if area_text.is_empty() {
            areas.push(None);
            continue;
        }

        let area = area_text.parse::<f64>().map_err(|_| {
            format!("invalid `Area` at row {spreadsheet_row} (`{area_text}`): expected a number")
        })?;
        if !area.is_finite() || area < 0.0 {
            return Err(format!(
                "invalid `Area` at row {spreadsheet_row} (`{area_text}`): expected a finite non-negative number"
            ));
        }

        let group = position_groups[row_index].clone();
        let sum = sums.entry(group).or_insert(0.0);
        *sum += area;
        if !sum.is_finite() {
            return Err(format!(
                "sum of `Area` is not finite for stereospecific positions at row {spreadsheet_row}"
            ));
        }
        areas.push(Some(area));
    }

    for (row_index, group) in position_groups.iter().enumerate() {
        if !sums.contains_key(group) {
            let spreadsheet_row = row_index + 2;
            return Err(format!(
                "cannot normalize `Area` at row {spreadsheet_row}: no numeric `Area` values for the corresponding positions"
            ));
        }
    }

    let mut values = Vec::with_capacity(areas.len());
    for (row_index, area) in areas.into_iter().enumerate() {
        let Some(area) = area else {
            values.push(String::new());
            continue;
        };

        let group = &position_groups[row_index];
        let sum = sums.get(group).copied().unwrap_or(0.0);
        if sum <= 0.0 {
            let spreadsheet_row = row_index + 2;
            return Err(format!(
                "cannot normalize `Area` at row {spreadsheet_row}: sum of `Area` for the corresponding positions is zero"
            ));
        }
        let multiplier = group.as_ref().map(Vec::len).unwrap_or(1);
        let value = area / sum * multiplier as f64;
        if !value.is_finite() {
            let spreadsheet_row = row_index + 2;
            return Err(format!(
                "cannot normalize `Area` at row {spreadsheet_row}: calculated `Value` is not finite"
            ));
        }
        values.push(value.to_string());
    }

    Ok(values)
}

fn constant_value(table: &Table, position: usize, column: &str) -> Result<String, String> {
    let first = cell(&table.rows[0], position).trim();
    if table
        .rows
        .iter()
        .skip(1)
        .any(|row| cell(row, position).trim() != first)
    {
        return Err(format!("column `{column}` must have the same value in every row"));
    }
    Ok(first.to_owned())
}

fn cell(row: &[String], position: usize) -> &str {
    row.get(position).map(String::as_str).unwrap_or_default()
}

fn parse_date(value: &str) -> Result<(String, String, String), String> {
    let parts: Vec<&str> = value.split('-').collect();
    if parts.len() != 3
        || parts[0].len() != 4
        || parts[1].len() != 2
        || parts[2].len() != 2
        || parts.iter().any(|part| !part.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return Err(format!("`Date` must use YYYY-MM-DD, got `{value}`"));
    }
    let year = parts[0]
        .parse::<u16>()
        .map_err(|_| format!("invalid year in `Date` `{value}`"))?;
    let month = parts[1]
        .parse::<u8>()
        .map_err(|_| format!("invalid month in `Date` `{value}`"))?;
    let day = parts[2]
        .parse::<u8>()
        .map_err(|_| format!("invalid day in `Date` `{value}`"))?;
    if year == 0 || !(1..=12).contains(&month) {
        return Err(format!("`Date` is not a valid calendar date: `{value}`"));
    }
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        _ => unreachable!(),
    };
    if !(1..=days_in_month).contains(&day) {
        return Err(format!("`Date` is not a valid calendar date: `{value}`"));
    }
    Ok((
        format!("{year:04}"),
        month.to_string(),
        day.to_string(),
    ))
}

fn parse_stereospecific_numbers(value: &str) -> Result<Vec<u8>, String> {
    if value.is_empty() {
        return Err("value is empty".to_owned());
    }

    // В старом CSV список записывался без квадратных скобок (`1,2,3`),
    // тогда как RON требует sequence (`[1,2,3]`). Сначала пробуем штатный
    // RON-разбор, а затем — только преобразование старой scalar-записи в sequence.
    let numbers: Vec<u8> = match ron::from_str(value) {
        Ok(numbers) => numbers,
        Err(_) => ron::from_str(&format!("[{value}]"))
            .map_err(|error| format!("expected a RON list of stereospecific numbers: {error}"))?,
    };

    if !lipid::is_valid_stereospecific_numbers(&numbers) {
        return Err(concat!(
            "expected a non-empty non-decreasing sequence of 1, 2, 3 ",
            "(repetitions are allowed)"
        )
        .to_owned());
    }
    Ok(numbers)
}

fn convert_fatty_acid(value: &str) -> Result<String, String> {
    if value.is_empty() {
        return Ok(String::new());
    }
    // Старое поле хранит RON-карту с ключами Carbon / Indices. Разбираем
    // её RON-парсером, затем конвертируем полученное значение в тип legacy-схемы.
    let legacy_value: ron::Value = ron::from_str(value)
        .map_err(|error| format!("expected a legacy RON map: {error}"))?;
    let legacy: LegacyFattyAcid = legacy_value
        .into_rust()
        .map_err(|error| format!("invalid legacy FattyAcid value: {error}"))?;
    let acids = vec![fatty_acid::FattyAcid {
        chain_length: legacy.carbon,
        unsaturated_bonds: legacy
            .indices
            .into_iter()
            .map(|index| fatty_acid::UnsaturatedBond {
                position: index.index,
                kind: if index.triple {
                    fatty_acid::UnsaturatedBondKind::Triple
                } else {
                    fatty_acid::UnsaturatedBondKind::Double(Some(if index.parity {
                        fatty_acid::Geometry::Trans
                    } else {
                        fatty_acid::Geometry::Cis
                    }))
                },
            })
            .collect(),
    }];
    if let Some(problem) = acids[0].problem() {
        return Err(problem);
    }
    fatty_acid::ron_options()
        .to_string(&acids)
        .map_err(|error| error.to_string())
}

/// Переводит процент в долю от числа стереоспецифических позиций.
/// Например, `28.1` при трёх позициях превращается в `0.843`.
fn scale_percent(value: &str, multiplier: usize) -> Result<String, String> {
    if multiplier == 0 {
        return Err("multiplier must be positive".to_owned());
    }
    let parsed = value
        .parse::<f64>()
        .map_err(|_| "expected a number".to_owned())?;
    if !parsed.is_finite() || !(0.0..=100.0).contains(&parsed) {
        return Err("percentage must be a finite number from 0 to 100".to_owned());
    }

    let (mantissa, exponent) = match value.find(|character| matches!(character, 'e' | 'E')) {
        Some(position) => {
            let exponent = value[position + 1..]
                .parse::<i32>()
                .map_err(|_| "invalid decimal exponent".to_owned())?;
            (&value[..position], exponent)
        }
        None => (value, 0),
    };
    let (negative, mantissa) = if let Some(rest) = mantissa.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = mantissa.strip_prefix('+') {
        (false, rest)
    } else {
        (false, mantissa)
    };

    let mut parts = mantissa.split('.');
    let integer = parts.next().unwrap_or_default();
    let fraction = parts.next().unwrap_or_default();
    if parts.next().is_some()
        || (integer.is_empty() && fraction.is_empty())
        || !integer.bytes().all(|byte| byte.is_ascii_digit())
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err("expected a decimal number".to_owned());
    }

    let mut digits: Vec<u8> = integer
        .bytes()
        .chain(fraction.bytes())
        .map(|byte| byte - b'0')
        .collect();
    let mut carry = 0usize;
    for digit in digits.iter_mut().rev() {
        let product = usize::from(*digit) * multiplier + carry;
        *digit = (product % 10) as u8;
        carry = product / 10;
    }
    while carry > 0 {
        digits.insert(0, (carry % 10) as u8);
        carry /= 10;
    }

    let Some(first_nonzero) = digits.iter().position(|digit| *digit != 0) else {
        return Ok("0".to_owned());
    };
    digits.drain(..first_nonzero);
    let digits: String = digits.into_iter().map(|digit| char::from(b'0' + digit)).collect();
    let fraction_len = i32::try_from(fraction.len())
        .map_err(|_| "decimal value is too long".to_owned())?;
    let scale = exponent
        .checked_sub(fraction_len)
        .and_then(|scale| scale.checked_sub(2))
        .ok_or_else(|| "decimal exponent is out of range".to_owned())?;

    let mut result = if scale >= 0 {
        let zeros = usize::try_from(scale)
            .map_err(|_| "decimal exponent is too large".to_owned())?;
        format!("{digits}{}", "0".repeat(zeros))
    } else {
        let decimal_position = i64::try_from(digits.len()).unwrap_or(i64::MAX) + i64::from(scale);
        if decimal_position > 0 {
            let split = usize::try_from(decimal_position).unwrap_or(digits.len());
            format!("{}.{}", &digits[..split], &digits[split..])
        } else {
            let zeros = usize::try_from(-decimal_position)
                .map_err(|_| "decimal exponent is too small".to_owned())?;
            format!("0.{}{digits}", "0".repeat(zeros))
        }
    };

    if result.contains('.') {
        while result.ends_with('0') {
            result.pop();
        }
        if result.ends_with('.') {
            result.pop();
        }
    }
    if let Some(dot) = result.find('.') {
        let integer_part = result[..dot].trim_start_matches('0');
        let integer_part = if integer_part.is_empty() { "0" } else { integer_part };
        result = format!("{integer_part}{}", &result[dot..]);
    } else {
        let normalized = result.trim_start_matches('0');
        result = if normalized.is_empty() {
            "0".to_owned()
        } else {
            normalized.to_owned()
        };
    }
    if negative && result != "0" {
        result.insert(0, '-');
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEGACY: &str = include_str!("../tests/data/legacy_euonymus.csv");

    #[test]
    fn converts_old_schema_without_inventing_group() {
        let table = Table::parse(LEGACY).unwrap();
        let migrated = migrate_table(&table).unwrap();
        assert_eq!(
            migrated.table.header.iter().map(String::as_str).collect::<Vec<_>>(),
            vec![
                "ID", "Index", "Year", "Month", "Day", "Genus", "Species", "Name", "Lipid",
                "Method", "Label", "FattyAcid", "Value"
            ]
        );
        assert!(!migrated.table.header.iter().any(|column| column == "Group"));
        assert_eq!(migrated.table.rows[0][0], r#"(doi:"10.1007/s11746-014-2553-8")"#);
        assert_eq!(migrated.table.rows[0][1], "1");
        assert_eq!(migrated.table.rows[0][2], "2014");
        assert_eq!(migrated.table.rows[0][3], "10");
        assert_eq!(migrated.table.rows[0][4], "21");
        assert_eq!(migrated.table.rows[0][5], r#"["Euonymus"]"#);
        assert_eq!(migrated.table.rows[0][6], r#"["Euonymus bungeanus"]"#);
        assert_eq!(migrated.table.rows[0][8], "Triacylglycerol([1,2,3])");
        assert_eq!(migrated.table.rows[0][9], "Experimental");
        assert_eq!(migrated.table.rows[0][10], r#"["Palmitic"]"#);
        assert_eq!(
            migrated.table.rows[0][11],
            "[(chain_length:16,unsaturated_bonds:[])]"
        );
        assert_eq!(migrated.table.rows[0][12], "0.843");
        assert_eq!(migrated.table.rows[1][8], "Triacylglycerol([2])");
        assert_eq!(
            migrated.table.rows[1][11],
            "[(chain_length:18,unsaturated_bonds:[(position:9,kind:Double(Cis))])]"
        );
        assert_eq!(migrated.table.rows[1][12], "0.112");
        assert_eq!(migrated.table.rows.len(), 12);
        assert_eq!(migrated.table.rows[5][12], "0.039");
        assert_eq!(migrated.table.rows[6][8], "Triacylglycerol([2])");
        assert_eq!(migrated.table.rows[8][12], "0.002");
        assert_eq!(migrated.table.rows[11][12], "0.021");
        let sum_for = |lipid: &str| -> f64 {
            migrated.table.rows.iter()
                .filter(|row| row[8] == lipid)
                .map(|row| row[12].parse::<f64>().unwrap())
                .sum()
        };
        assert!((sum_for("Triacylglycerol([1,2,3])") - 3.0).abs() < 1e-10);
        assert!((sum_for("Triacylglycerol([2])") - 0.999).abs() < 1e-10);
        assert_eq!(
            migrated.target_file_name,
            "{Lipid=Triacylglycerol}{Index=1}{Name=E. bungeanus}.csv"
        );
    }

    #[test]
    fn combines_legacy_internal_id_and_doi() {
        let mut table = Table::parse(LEGACY).unwrap();
        let doi_position = table.column_position("DOI").unwrap();
        table.header.insert(doi_position + 1, "ID".to_owned());
        for (index, row) in table.rows.iter_mut().enumerate() {
            row.insert(
                doi_position + 1,
                crate::id::internal("Lab", 1658 + index as u64).render(),
            );
        }
        let migrated = migrate_table(&table).unwrap();
        assert_eq!(
            migrated.table.rows[0][0],
            r#"(internal:(name:"Lab",index:1658),doi:"10.1007/s11746-014-2553-8")"#
        );
    }

    #[test]
    fn converts_legacy_id_to_internal_when_no_doi_is_available() {
        let mut table = Table::parse(LEGACY).unwrap();
        let doi_position = table.column_position("DOI").unwrap();
        table.header.remove(doi_position);
        for row in &mut table.rows {
            row.remove(doi_position);
        }
        table.header.insert(0, "ID".to_owned());
        for (index, row) in table.rows.iter_mut().enumerate() {
            row.insert(
                0,
                crate::id::internal("Lab", 1658 + index as u64).render(),
            );
        }

        let migrated = migrate_table(&table).unwrap();
        assert!(!migrated.table.header.iter().any(|column| column == "DOI"));
        assert_eq!(migrated.table.header[0], "ID");
        assert_eq!(
            migrated.table.rows[0][0],
            r#"(internal:(name:"Lab",index:1658))"#
        );
        assert_eq!(migrated.table.rows[0][1], "1");
        assert_eq!(migrated.table.header.len(), migrated.table.rows[0].len());
    }

    #[test]
    fn preserves_multiple_structured_internal_ids_during_legacy_migration() {
        let mut table = Table::parse(LEGACY).unwrap();
        let doi_position = table.column_position("DOI").unwrap();
        table.header.remove(doi_position);
        for row in &mut table.rows {
            row.remove(doi_position);
        }
        table.header.insert(0, "ID".to_owned());
        for (index, row) in table.rows.iter_mut().enumerate() {
            row.insert(
                0,
                crate::id::internal("Lab", 2000 + index as u64).render(),
            );
        }

        let migrated = migrate_table(&table).unwrap();
        assert_eq!(
            migrated.table.rows[0][0],
            r#"(internal:(name:"Lab",index:2000))"#
        );
        assert_eq!(
            migrated.table.rows[1][0],
            r#"(internal:(name:"Lab",index:2001))"#
        );
        assert_eq!(
            migrated.target_file_name,
            "{Lipid=Triacylglycerol}{Id=2000}{Id=2001}{Id=2002}{Id=2003}{Id=2004}{Id=2005}{Id=2006}{Id=2007}{Id=2008}{Id=2009}{Id=2010}{Id=2011}{Index=1}{Name=E. bungeanus}.csv"
        );
    }

    #[test]
    fn preserves_multi_part_index_during_legacy_migration() {
        let mut table = Table::parse(LEGACY).unwrap();
        for row in &mut table.rows {
            row[3] = "4.2.1.8".to_owned();
        }

        let migrated = migrate_table(&table).unwrap();
        assert_eq!(migrated.table.rows[0][1], "4.2.1.8");
        assert_eq!(
            migrated.target_file_name,
            "{Lipid=Triacylglycerol}{Index=4.2.1.8}{Name=E. bungeanus}.csv"
        );
    }

    #[test]
    fn preserves_method_and_appends_unknown_columns_unchanged() {
        let mut table = Table::parse(LEGACY).unwrap();
        // Известные необязательные поля стоят среди legacy-колонок, а неизвестное
        // поле BatchId переносится в конец без изменения взаимного порядка.
        table.header.insert(2, "RetentionTime".to_owned());
        table.header.insert(8, "Method".to_owned());
        table.header.insert(0, "ID".to_owned());
        table.header.push("Area".to_owned());
        table.header.push("BatchId".to_owned());
        for (index, row) in table.rows.iter_mut().enumerate() {
            row.insert(2, format!("{} min", 12.5 + index as f64));
            row.insert(
                8,
                if index == 0 {
                    "Calculated(External)".to_owned()
                } else {
                    "Experimental".to_owned()
                },
            );
            row.insert(0, String::new());
            row.push((index + 10).to_string());
            row.push(format!("batch-{}", index + 1));
        }

        let migrated = migrate_table(&table).unwrap();
        assert_eq!(
            migrated.table.header,
            vec![
                "ID", "Index", "Year", "Month", "Day", "Genus", "Species", "Name",
                "Lipid", "Method", "Label", "FattyAcid", "RetentionTime", "Area", "Value",
                "BatchId",
            ]
        );
        // Старый DOI перенесён в ID; Method сохранён на своём месте.
        assert_eq!(migrated.table.rows[0][0], r#"(doi:"10.1007/s11746-014-2553-8")"#);
        assert_eq!(migrated.table.rows[0][9], "Calculated(External)");
        assert_eq!(migrated.table.rows[1][9], "Experimental");
        // Необязательные известные колонки стоят в канонических позициях.
        assert_eq!(migrated.table.rows[0][12], "12.5 min");
        assert_eq!(migrated.table.rows[1][12], "13.5 min");
        assert_eq!(migrated.table.rows[0][13], "10");
        assert_eq!(migrated.table.rows[1][13], "11");
        // Неизвестные дополнительные колонки копируются в конец.
        assert_eq!(migrated.table.rows[0][15], "batch-1");
        assert_eq!(migrated.table.rows[1][15], "batch-2");
    }

    #[test]
    fn derives_value_from_area_per_stereospecific_positions_when_value_column_is_absent() {
        let mut table = Table::parse(LEGACY).unwrap();
        let value_position = table.column_position("Value").unwrap();
        table.header.remove(value_position);
        let areas = [10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 1.0, 2.0, 3.0, 4.0, 5.0, 5.0];
        for (row, area) in table.rows.iter_mut().zip(areas) {
            row.remove(value_position);
            row.push(area.to_string());
        }
        table.header.push("Area".to_owned());

        let migrated = migrate_table(&table).unwrap();
        assert_eq!(
            migrated.table.header.iter().map(String::as_str).collect::<Vec<_>>(),
            vec![
                "ID", "Index", "Year", "Month", "Day", "Genus", "Species", "Name", "Lipid",
                "Method", "Label", "FattyAcid", "Area", "Value",
            ]
        );
        let area_position = migrated.table.column_position("Area").unwrap();
        let value_position = migrated.table.column_position("Value").unwrap();
        assert_eq!(migrated.table.rows[0][area_position], "10");
        assert_eq!(migrated.table.rows[11][area_position], "5");

        let sum_for = |lipid: &str| -> f64 {
            migrated
                .table
                .rows
                .iter()
                .filter(|row| row[8] == lipid)
                .map(|row| row[value_position].parse::<f64>().unwrap())
                .sum()
        };
        assert!((sum_for("Triacylglycerol([1,2,3])") - 3.0).abs() < 1e-10);
        assert!((sum_for("Triacylglycerol([2])") - 1.0).abs() < 1e-10);
        assert!((migrated.table.rows[0][value_position].parse::<f64>().unwrap()
            - (10.0 / 210.0 * 3.0))
            .abs()
            < 1e-10);
        assert!((migrated.table.rows[6][value_position].parse::<f64>().unwrap()
            - (1.0 / 20.0))
            .abs()
            < 1e-10);
    }

    #[test]
    fn area_normalization_uses_the_number_of_repeated_stereospecific_positions() {
        let mut table = Table::parse(LEGACY).unwrap();
        let value_position = table.column_position("Value").unwrap();
        let stereospecific_position = table.column_position("StereospecificNumbers").unwrap();
        table.header.remove(value_position);
        for (index, row) in table.rows.iter_mut().enumerate() {
            row.remove(value_position);
            if index >= 6 {
                row[stereospecific_position] = "1,2,2,3".to_owned();
            }
            row.push((index + 1).to_string());
        }
        table.header.push("Area".to_owned());

        let migrated = migrate_table(&table).unwrap();
        let value_position = migrated.table.column_position("Value").unwrap();
        let repeated_positions_sum: f64 = migrated
            .table
            .rows
            .iter()
            .filter(|row| row[8] == "Triacylglycerol([1,2,2,3])")
            .map(|row| row[value_position].parse::<f64>().unwrap())
            .sum();
        assert!((repeated_positions_sum - 4.0).abs() < 1e-10);
    }

    #[test]
    fn uses_existing_value_when_both_value_and_area_are_present() {
        let mut table = Table::parse(LEGACY).unwrap();
        table.header.push("Area".to_owned());
        for (index, row) in table.rows.iter_mut().enumerate() {
            row.push((index + 1).to_string());
        }

        let migrated = migrate_table(&table).unwrap();
        let area_position = migrated.table.column_position("Area").unwrap();
        let value_position = migrated.table.column_position("Value").unwrap();
        assert_eq!(migrated.table.rows[0][area_position], "1");
        // Value from the old percentage column remains authoritative.
        assert_eq!(migrated.table.rows[0][value_position], "0.843");
    }

    #[test]
    fn requires_either_value_or_area() {
        let mut table = Table::parse(LEGACY).unwrap();
        let value_position = table.column_position("Value").unwrap();
        table.header.remove(value_position);
        for row in &mut table.rows {
            row.remove(value_position);
        }

        assert!(migrate_table(&table)
            .err()
            .unwrap()
            .contains("missing legacy column `Value` (or `Area` to derive it)"));
    }

    #[test]
    fn rejects_zero_area_sum_when_deriving_value() {
        let mut table = Table::parse(LEGACY).unwrap();
        let value_position = table.column_position("Value").unwrap();
        table.header.remove(value_position);
        for row in &mut table.rows {
            row.remove(value_position);
            row.push("0".to_owned());
        }
        table.header.push("Area".to_owned());

        assert!(migrate_table(&table)
            .err()
            .unwrap()
            .contains("sum of `Area` for the corresponding positions is zero"));
    }

    #[test]
    fn defaults_method_only_when_source_does_not_have_it() {
        let table = Table::parse(LEGACY).unwrap();
        let migrated = migrate_table(&table).unwrap();
        assert_eq!(migrated.table.rows[0][9], "Experimental");
    }

    #[test]
    fn maps_parity_to_double_bond_geometry_and_triple_bonds() {
        let trans = convert_fatty_acid(
            r#"{"Carbon":18,"Indices":[{"Index":9,"Triple":false,"Parity":true}]}"#,
        )
        .unwrap();
        assert!(trans.contains("Double(Trans)"));
        let triple = convert_fatty_acid(
            r#"{"Carbon":18,"Indices":[{"Index":9,"Triple":true,"Parity":false}]}"#,
        )
        .unwrap();
        assert!(triple.contains("kind:Triple"));
    }

    #[test]
    fn validates_dates_and_parses_legacy_and_ron_number_lists_with_ron() {
        assert!(parse_date("2014-02-29").is_err());
        assert!(parse_date("2016-02-29").is_ok());
        assert_eq!(parse_stereospecific_numbers("1,3").unwrap(), vec![1, 3]);
        assert_eq!(parse_stereospecific_numbers("2").unwrap(), vec![2]);
        assert_eq!(
            parse_stereospecific_numbers("[1,2,3]").unwrap(),
            vec![1, 2, 3]
        );
        assert!(parse_stereospecific_numbers("3,1").is_err());
        assert!(parse_stereospecific_numbers("1,,3").is_err());
        assert!(parse_stereospecific_numbers("").is_err());
    }

    #[test]
    fn parses_legacy_fatty_acid_ron_map() {
        let converted = convert_fatty_acid(
            r#"{"Carbon":18,"Indices":[{"Index":9,"Triple":false,"Parity":true}]}"#,
        )
        .unwrap();
        assert_eq!(
            converted,
            "[(chain_length:18,unsaturated_bonds:[(position:9,kind:Double(Trans))])]"
        );
    }

    #[test]
    fn scales_percentages_exactly() {
        assert_eq!(scale_percent("28.1", 3).unwrap(), "0.843");
        assert_eq!(scale_percent("0.2", 1).unwrap(), "0.002");
        assert_eq!(scale_percent("100", 3).unwrap(), "3");
        assert_eq!(scale_percent("1.2e1", 2).unwrap(), "0.24");
        assert_eq!(scale_percent("0.00", 3).unwrap(), "0");
        assert!(scale_percent("100.1", 3).is_err());
    }
}

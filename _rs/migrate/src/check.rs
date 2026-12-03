//! Проверки одного csv-файла. Без обращения к диску: на входе уже разобранная
//! таблица, на выходе проблемы и краткие сведения для проверок каталога.
//!
//! Что проверяется:
//! * колонки: стандартный список и порядок; `ID` обязателен, `Month`, `Day`, `Area` и
//!   `RetentionTime` необязательны; необязательная `Group` — обычная строка и
//!   может находиться в любом месте заголовка; стереоспецифические
//!   номера входят в значение `Lipid` только для `Triacylglycerol`;
//! * в каждой строке: непустые поля, формат `ID`, `Index`, `Year`, опциональные
//!   `Month` и `Day`, массивы `Genus`, `Species` и `Label`, `FattyAcid`
//!   (RON-список жирных кислот; пустая ячейка — `None`, допустимый для
//!   неопознанных компонентов; тогда `Label` тоже пустой),
//!   `Value` (от 0 до 1 для обычных липидов, до числа позиций для Triacylglycerol;
//!   при `Method` `Calculated(_)` допустимы отрицательные значения; `EPSILON` — след);
//! * `doi`, если указан в `ID`, одинаков во всех строках; `internal` содержит
//!   название источника и числовой индекс и может различаться; оба поля могут
//!   присутствовать одновременно; `Index`, `Year`, `Month`, `Genus`, `Species`,
//!   `Name` и базовый тип `Lipid` постоянны; `Day` проверяется отдельно в каждой строке
//!   и может различаться между измерениями в одном файле;
//! * сумма `Value` примерно равна 1 для обычных липидов; для каждого значения
//!   `Triacylglycerol([…])` целевая сумма и максимум одной ячейки равны числу позиций,
//!   базовый допуск также умножается на число позиций;
//! * непустой массив `Label` не повторяется внутри группы, соответствует по длине
//!   массиву `FattyAcid`, а `FattyAcid` у одной метки одинаков;
//! * имя файла совпадает с построенным из данных.

use crate::{
    columns,
    fatty_acid::FattyAcid,
    file_name,
    id,
    lipid,
    method,
    problem::Problem,
    table::Table,
    text::quote_list,
};
use std::collections::{btree_map::Entry, BTreeMap, BTreeSet};

/// Запас на ошибки округления чисел с плавающей точкой при сравнении с допуском.
const EPSILON: f64 = 1e-9;

/// Сведения о файле для проверок каталога и для README.md.
#[derive(Debug, Clone)]
pub struct Summary {
    pub relative: String,
    pub file_name: String,
    pub ids: Vec<id::Parsed>,
    pub index: String,
    pub year: String,
    pub month: String,
    pub day: String,
    pub genus: String,
    pub species: String,
    pub name: String,
    pub lipid: String,
}

pub struct FileReport {
    pub problems: Vec<Problem>,
    /// `None`, если файл настолько испорчен, что сведений о нём нет.
    pub summary: Option<Summary>,
}

/// Проверяет таблицу. `tolerance` — базовый абсолютный допуск на одну позицию.
/// Для обычных липидов используется `tolerance`; для Triacylglycerol допуск
/// умножается на количество элементов в списке стереоспецифических позиций.
pub fn check_file(
    relative: &str,
    actual_file_name: &str,
    table: &Table,
    tolerance: f64,
) -> FileReport {
    let mut reporter = Reporter::new(relative);

    if table.has_byte_order_mark {
        reporter.error("the file starts with a byte order mark; remove it with --fix");
    }

    let Some(positions) = check_header(&table.header, &mut reporter) else {
        return reporter.finish(None);
    };
    if table.rows.is_empty() {
        reporter.error("the file has no data rows");
        return reporter.finish(None);
    }

    let mut findings = Findings::default();
    let mut groups: BTreeMap<String, Group> = BTreeMap::new();
    let mut fatty_acids: BTreeMap<Vec<String>, Vec<FattyAcid>> = BTreeMap::new();
    let mut base_lipids = BTreeSet::new();
    let mut parsed_ids = BTreeSet::new();

    for (row_number, row) in table.rows.iter().enumerate() {
        // Номер строки как в таблице (Excel): заголовок — строка 1
        let spreadsheet_row = row_number + 2;

        for (column_position, value) in row.iter().enumerate() {
            if value.trim() != value.as_str() {
                findings.error(
                    spreadsheet_row,
                    format!(
                        "column `{}` has surrounding whitespace; fix it with --fix",
                        table.header[column_position]
                    ),
                );
            }
        }

        let required = vec![
            (columns::ID, positions.id),
            (columns::INDEX, positions.index),
            (columns::YEAR, positions.year),
            (columns::SPECIES, positions.species),
            (columns::NAME, positions.name),
            (columns::LIPID, positions.lipid),
            (columns::METHOD, positions.method),
        ];
        for (name, position) in required {
            if cell(row, position).is_empty() {
                findings.error(spreadsheet_row, format!("column `{name}` is empty"));
            }
        }
        let genus_text = cell(row, positions.genus);
        let genus_values = if genus_text.is_empty() {
            findings.warning(
                spreadsheet_row,
                format!("column `{}` is empty", columns::GENUS),
            );
            None
        } else {
            match parse_ron_string_array(genus_text) {
                Ok(values) => {
                    if values.is_empty() {
                        findings.warning(
                            spreadsheet_row,
                            format!("column `{}` is an empty array", columns::GENUS),
                        );
                    }
                    if values.iter().any(|value| value.trim().is_empty()) {
                        findings.error(
                            spreadsheet_row,
                            format!("column `{}` must not contain empty items", columns::GENUS),
                        );
                    }
                    Some(values)
                }
                Err(error) => {
                    findings.error(
                        spreadsheet_row,
                        format!(
                            "column `{}` is not a valid RON string array: {error}",
                            columns::GENUS
                        ),
                    );
                    None
                }
            }
        };

        let species_text = cell(row, positions.species);
        let species_values = if species_text.is_empty() {
            None // Пустота уже отмечена общей проверкой обязательных полей.
        } else {
            match parse_ron_string_array(species_text) {
                Ok(values) => {
                    if values.is_empty() {
                        findings.error(
                            spreadsheet_row,
                            format!("column `{}` must not be an empty array", columns::SPECIES),
                        );
                    }
                    if values.iter().any(|value| value.trim().is_empty()) {
                        findings.error(
                            spreadsheet_row,
                            format!("column `{}` must not contain empty items", columns::SPECIES),
                        );
                    }
                    Some(values)
                }
                Err(error) => {
                    findings.error(
                        spreadsheet_row,
                        format!(
                            "column `{}` is not a valid RON string array: {error}",
                            columns::SPECIES
                        ),
                    );
                    None
                }
            }
        };
        if let (Some(genera), Some(species)) = (&genus_values, &species_values) {
            if genera.len() != species.len() {
                findings.error(
                    spreadsheet_row,
                    format!(
                        "columns `{}` and `{}` must have the same number of items ({} and {})",
                        columns::GENUS,
                        columns::SPECIES,
                        genera.len(),
                        species.len()
                    ),
                );
            } else {
                for (genus, species) in genera.iter().zip(species) {
                    if !genus.is_empty() && !species.starts_with(genus) {
                        findings.warning(
                            spreadsheet_row,
                            format!(
                                "`Species` `{species}` does not start with `Genus` `{genus}`"
                            ),
                        );
                    }
                }
            }
        }

        let id_text = cell(row, positions.id);
        if !id_text.is_empty() {
            match id::parse(id_text) {
                Ok(parsed) => {
                    if let Some(doi) = parsed.doi.as_deref() {
                        if !is_valid_doi(doi) {
                            findings.error(
                                spreadsheet_row,
                                format!("`ID` DOI must look like `10.1234/suffix`, got `{doi}`"),
                            );
                        }
                    }
                    if let Some(internal) = parsed.internal.as_ref() {
                        if internal.name.trim().is_empty() {
                            findings.error(
                                spreadsheet_row,
                                "`ID.internal.name` must not be empty".to_owned(),
                            );
                        }
                    }
                    parsed_ids.insert(parsed);
                }
                Err(error) => findings.error(
                    spreadsheet_row,
                    format!("column `{}` is not a valid RON identifier structure: {error}", columns::ID),
                ),
            }
        }

        let index = cell(row, positions.index);
        if !index.is_empty() {
            if !crate::index::is_valid(index) {
                findings.error(
                    spreadsheet_row,
                    format!(
                        "`Index` must be a dot-separated sequence of numbers, got `{index}`"
                    ),
                );
            } else if crate::index::has_leading_zero(index) {
                findings.warning(
                    spreadsheet_row,
                    format!("`Index` `{index}` has a leading zero in one of its parts"),
                );
            }
        }

        let year = cell(row, positions.year);
        let month = cell_optional(row, positions.month);
        let day = cell_optional(row, positions.day);
        if !is_valid_year(year) {
            findings.error(
                spreadsheet_row,
                format!("`Year` must be a four-digit year, got `{year}`"),
            );
        }
        if !month.is_empty() {
            if year.is_empty() {
                findings.error(
                    spreadsheet_row,
                    "`Month` requires `Year`".to_owned(),
                );
            }
            if !is_valid_month(month) {
                findings.error(
                    spreadsheet_row,
                    format!("`Month` must be a number from 1 to 12, got `{month}`"),
                );
            }
        }
        if !day.is_empty() {
            if month.is_empty() {
                findings.error(
                    spreadsheet_row,
                    "`Day` requires `Month`".to_owned(),
                );
            } else if !is_valid_day(year, month, day) {
                findings.error(
                    spreadsheet_row,
                    format!("`Day` is not valid for `{year}-{month}`: `{day}`"),
                );
            }
        }

        let method_text = cell(row, positions.method);
        let parsed_method = if method_text.is_empty() {
            None // Пустое значение уже отмечено общей проверкой обязательных полей.
        } else {
            match method::parse(method_text) {
                Ok(parsed) => Some(parsed),
                Err(error) => {
                    findings.error(
                        spreadsheet_row,
                        format!("column `{}` is not a valid RON enum: {error}", columns::METHOD),
                    );
                    None
                }
            }
        };

        let lipid_text = cell(row, positions.lipid);
        let (group_key, expected_sum) = match lipid::parse(lipid_text) {
            Ok(parsed) => {
                if !parsed.name.is_empty() {
                    base_lipids.insert(parsed.name.to_owned());
                }
                match &parsed.stereospecific_numbers {
                    Some(numbers) => (parsed.render(), numbers.len()),
                    None => (String::new(), 1),
                }
            }
            Err(error) => {
                findings.error(
                    spreadsheet_row,
                    format!("invalid `Lipid` value `{lipid_text}`: {error}"),
                );
                (lipid_text.to_owned(), 1)
            }
        };

        let label = cell(row, positions.label);
        let fatty_acid_text = cell(row, positions.fatty_acid);
        if fatty_acid_text.is_empty() {
            // Пустой `FattyAcid` — это None для неопознанного компонента; в такой
            // строке `Label` также обязан быть пустым.
            if !label.is_empty() {
                findings.error(
                    spreadsheet_row,
                    format!(
                        "column `{}` must be empty when `{}` is empty",
                        columns::LABEL,
                        columns::FATTY_ACID
                    ),
                );
            }
        } else {
            let label_values = if label.is_empty() {
                findings.error(
                    spreadsheet_row,
                    format!("column `{}` is empty", columns::LABEL),
                );
                None
            } else {
                match parse_ron_string_array(label) {
                    Ok(values) => {
                        if values.is_empty() {
                            findings.error(
                                spreadsheet_row,
                                format!("column `{}` must not be an empty array", columns::LABEL),
                            );
                        }
                        if values.iter().any(|value| value.trim().is_empty()) {
                            findings.error(
                                spreadsheet_row,
                                format!("column `{}` must not contain empty items", columns::LABEL),
                            );
                        }
                        Some(values)
                    }
                    Err(error) => {
                        findings.error(
                            spreadsheet_row,
                            format!(
                                "column `{}` is not a valid RON string array: {error}",
                                columns::LABEL
                            ),
                        );
                        None
                    }
                }
            };

            match FattyAcid::parse_list(fatty_acid_text) {
                Ok(list) => {
                    if list.is_empty() {
                        findings.error(
                            spreadsheet_row,
                            format!(
                                "`FattyAcid` of `{label}` is an empty list; \
                                 leave the cell empty to represent None"
                            ),
                        );
                    }
                    for (number, fatty_acid) in list.iter().enumerate() {
                        if let Some(message) = fatty_acid.problem() {
                            // Номер элемента нужен, только если их несколько
                            let item = if list.len() > 1 {
                                format!(" (item {})", number + 1)
                            } else {
                                String::new()
                            };
                            findings.error(
                                spreadsheet_row,
                                format!("`FattyAcid` of `{label}`{item} {message}"),
                            );
                        }
                    }
                    if let Some(values) = label_values.as_ref() {
                        if values.len() != list.len() {
                            findings.error(
                                spreadsheet_row,
                                format!(
                                    "columns `{}` and `{}` must have the same number of items ({} and {})",
                                    columns::LABEL,
                                    columns::FATTY_ACID,
                                    values.len(),
                                    list.len()
                                ),
                            );
                        }
                        // Пустая метка не идентифицирует кислоту. Не сравниваем
                        // невалидные или неполные массивы между строками.
                        if !values.is_empty()
                            && values.iter().all(|value| !value.trim().is_empty())
                            && values.len() == list.len()
                        {
                            match fatty_acids.entry(values.clone()) {
                                Entry::Occupied(entry) => {
                                    if *entry.get() != list {
                                        findings.error(
                                            spreadsheet_row,
                                            format!(
                                                "label `{label}` has different `FattyAcid` values in the file"
                                            ),
                                        );
                                    }
                                }
                                Entry::Vacant(entry) => {
                                    entry.insert(list.clone());
                                }
                            }
                        }
                    }
                }
                Err(error) => findings.error(
                    spreadsheet_row,
                    format!("`FattyAcid` of `{label}` is not a valid RON list: {error}"),
                ),
            }
        }

        let group = groups
            .entry(group_key.clone())
            .or_insert_with(|| Group::new(expected_sum));
        if !fatty_acid_text.is_empty() {
            if let (Ok(values), Ok(acids)) = (
                parse_ron_string_array(label),
                FattyAcid::parse_list(fatty_acid_text),
            ) {
                if !values.is_empty()
                    && values.len() == acids.len()
                    && values.iter().all(|value| !value.trim().is_empty())
                    && !group.labels.insert(values)
                {
                    findings.error(
                        spreadsheet_row,
                        format!("label `{label}` is repeated{}", describe_group(&group_key)),
                    );
                }
            }
        }

        let value_text = cell(row, positions.value);
        if value_text == columns::TRACE_VALUE {
            // След: значение есть, но в сумму оно практически ничего не даёт
            group.values += 1;
        } else if !value_text.is_empty() {
            // У рассчитанных значений отрицательные допустимы
            let calculated = parsed_method
                .as_ref()
                .is_some_and(method::Parsed::is_calculated);
            match value_text.parse::<f64>() {
                Ok(value) if value.is_finite() => {
                    let maximum = expected_sum as f64;
                    if value <= maximum && (value >= 0.0 || calculated) {
                        group.sum += value;
                        group.values += 1;
                    } else if value < 0.0 {
                        findings.error(
                            spreadsheet_row,
                            format!(
                                "`Value` {value_text} is negative; negative values are allowed \
                                 only for `Method` `Calculated(_)`"
                            ),
                        );
                    } else if calculated {
                        findings.error(
                            spreadsheet_row,
                            format!(
                                "`Value` {value_text} is above {maximum} (maximum for this `Lipid` is the number of stereospecific positions)"
                            ),
                        );
                    } else {
                        findings.error(
                            spreadsheet_row,
                            format!(
                                "`Value` {value_text} is outside 0..{maximum} (maximum for this `Lipid` is the number of stereospecific positions)"
                            ),
                        );
                    }
                }
                _ => findings.error(
                    spreadsheet_row,
                    format!("`Value` must be a number, got `{value_text}`"),
                ),
            }
        }
    }
    findings.report(&mut reporter);

    let doi_values: BTreeSet<&str> = parsed_ids
        .iter()
        .filter_map(|parsed| parsed.doi.as_deref())
        .collect();
    if doi_values.len() > 1 {
        reporter.error(format!(
            "`ID.doi` must have one value per file, found {}",
            quote_list(doi_values.iter().copied())
        ));
    }

    let constant_columns = [
        (columns::INDEX, Some(positions.index)),
        (columns::YEAR, Some(positions.year)),
        (columns::MONTH, positions.month),
        (columns::NAME, Some(positions.name)),
    ];
    for (name, position) in constant_columns {
        let Some(position) = position else { continue };
        let values: BTreeSet<&str> = table.rows.iter().map(|row| cell(row, position)).collect();
        if values.len() > 1 {
            reporter.error(format!(
                "column `{name}` must have one value per file, found {}",
                quote_list(values.iter().copied())
            ));
        }
    }
    if base_lipids.len() > 1 {
        reporter.error(format!(
            "column `{}` must use one base lipid per file, found {}",
            columns::LIPID,
            quote_list(base_lipids.iter().map(String::as_str))
        ));
    }
    for value in &base_lipids {
        if ![lipid::TOTAL, lipid::NEUTRAL, lipid::PHOSPHO, lipid::TRIACYLGLYCEROL]
            .contains(&value.as_str())
        {
            reporter.warning(format!(
                "unknown lipid `{value}`: only the general checks are applied"
            ));
        }
    }

    for (name, position) in [
        (columns::GENUS, positions.genus),
        (columns::SPECIES, positions.species),
    ] {
        let values: BTreeSet<String> = table
            .rows
            .iter()
            .map(|row| {
                canonical_ron_string_array(cell(row, position))
                    .unwrap_or_else(|| cell(row, position).to_owned())
            })
            .collect();
        if values.len() > 1 {
            reporter.error(format!(
                "column `{name}` must have one value per file, found {}",
                quote_list(values.iter().map(String::as_str))
            ));
        }
    }

    for (key, group) in &groups {
        let target = describe_group(key);
        let group_tolerance = tolerance * group.expected_sum as f64;
        if group.values == 0 {
            reporter.error(format!("there are no values{target}"));
        } else if (group.sum - group.expected_sum as f64).abs() > group_tolerance + EPSILON {
            reporter.error(format!(
                "the sum of `Value`{target} is {:.4}, expected about {} (tolerance {group_tolerance})",
                group.sum, group.expected_sum
            ));
        }
    }

    // Имя файла строится по базовому липиду: стереоспецифические номера
    // могут различаться между строками одного файла.
    let first_lipid_name = table
        .rows
        .first()
        .and_then(|row| lipid::parse(cell(row, positions.lipid)).ok())
        .map(|parsed| parsed.name.to_owned());
    if let (Some(lipid_text), Some(index_text), Some(name_text)) = (
        first_lipid_name.as_deref(),
        table.constant_value(columns::INDEX).map(str::trim),
        table.constant_value(columns::NAME).map(str::trim),
    ) {
        let internal_ids = id::file_indices(parsed_ids.iter());
        match file_name::render(lipid_text, &internal_ids, index_text, name_text) {
            Ok(expected) if expected != actual_file_name => reporter.error(format!(
                "the file name should be `{expected}` (built from the data); rename it with --fix"
            )),
            Ok(_) => {}
            Err(message) => reporter.error(message),
        }
    }

    let first = &table.rows[0];
    let first_lipid = lipid::parse(cell(first, positions.lipid))
        .map(|parsed| parsed.name.to_owned())
        .unwrap_or_else(|_| cell(first, positions.lipid).to_owned());
    let summary = Summary {
        relative: relative.to_owned(),
        file_name: actual_file_name.to_owned(),
        ids: parsed_ids.into_iter().collect(),
        index: cell(first, positions.index).to_owned(),
        year: cell(first, positions.year).to_owned(),
        month: cell_optional(first, positions.month).to_owned(),
        day: cell_optional(first, positions.day).to_owned(),
        genus: canonical_ron_string_array(cell(first, positions.genus))
            .unwrap_or_else(|| cell(first, positions.genus).to_owned()),
        species: canonical_ron_string_array(cell(first, positions.species))
            .unwrap_or_else(|| cell(first, positions.species).to_owned()),
        name: cell(first, positions.name).to_owned(),
        lipid: first_lipid,
    };
    reporter.finish(Some(summary))
}

/// Ячейка без пробелов по краям (пробелы отдельно считаются ошибкой, а остальные
/// проверки не должны от них каскадом ломаться).
fn cell(row: &[String], position: usize) -> &str {
    row[position].trim()
}

/// Отсутствующая необязательная колонка эквивалентна пустой ячейке.
fn cell_optional(row: &[String], position: Option<usize>) -> &str {
    position.map(|position| cell(row, position)).unwrap_or_default()
}

fn describe_group(key: &str) -> String {
    if key.is_empty() {
        String::new()
    } else {
        format!(" for Lipid `{key}`")
    }
}

struct Group {
    sum: f64,
    /// Целевая сумма и максимальное значение одной ячейки `Value`.
    /// Для обычных липидов — 1, для Triacylglycerol — длина RON-списка позиций.
    expected_sum: usize,
    /// Сколько строк группы с числом в `Value`.
    values: usize,
    labels: BTreeSet<Vec<String>>,
}

impl Group {
    fn new(expected_sum: usize) -> Self {
        Self {
            sum: 0.0,
            expected_sum,
            values: 0,
            labels: BTreeSet::new(),
        }
    }
}

/// Позиции колонок в таблице, чей заголовок уже проверен.
struct Positions {
    id: usize,
    index: usize,
    year: usize,
    month: Option<usize>,
    day: Option<usize>,
    genus: usize,
    species: usize,
    name: usize,
    lipid: usize,
    method: usize,
    label: usize,
    fatty_acid: usize,
    value: usize,
}

impl Positions {
    fn from_header(header: &[String]) -> Option<Self> {
        let find = |name: &str| header.iter().position(|column| column.as_str() == name);
        Some(Self {
            id: find(columns::ID)?,
            index: find(columns::INDEX)?,
            year: find(columns::YEAR)?,
            month: find(columns::MONTH),
            day: find(columns::DAY),
            genus: find(columns::GENUS)?,
            species: find(columns::SPECIES)?,
            name: find(columns::NAME)?,
            lipid: find(columns::LIPID)?,
            method: find(columns::METHOD)?,
            label: find(columns::LABEL)?,
            fatty_acid: find(columns::FATTY_ACID)?,
            value: find(columns::VALUE)?,
        })
    }
}

/// Сверяет заголовок с ожидаемым. Ошибка сообщается один раз, дальше файл не
/// проверяется: без правильных колонок ячейки читать нельзя.
fn check_header(header: &[String], reporter: &mut Reporter) -> Option<Positions> {
    // Старое поле DOI больше не входит в текущую схему: его следует перенести
    // в ID через временную команду --migrate-doi.
    if header.iter().any(|column| column == "DOI") {
        reporter.error(r#"column `DOI` is obsolete; move it into the `doi` field of `ID` or run --migrate-doi"#);
        return None;
    }

    // Month и Day — необязательные колонки с фиксированным порядком.
    // Group — необязательная обычная строка; её положение не влияет на схему.
    if header.iter().filter(|column| column.as_str() == columns::GROUP).count() > 1 {
        reporter.error(format!("column `{}` occurs more than once", columns::GROUP));
        return None;
    }

    // Неизвестные колонки разрешены: они не участвуют в проверках и при
    // --sort-columns будут перенесены в конец без изменения имени и данных.
    // Здесь сравниваем только известные колонки, сохраняя проверку их порядка.
    let known_header: Vec<&str> = header
        .iter()
        .map(String::as_str)
        .filter(|column| *column != columns::GROUP)
        .filter(|column| columns::CSV_ORDER.contains(column))
        .collect();
    let expected: Vec<&str> = columns::CSV_ORDER
        .iter()
        .copied()
        .filter(|name| {
            !columns::is_optional_csv_column(name) || known_header.contains(name)
        })
        .collect();

    let required: Vec<&str> = columns::CSV_ORDER
        .iter()
        .copied()
        .filter(|name| !columns::is_optional_csv_column(name))
        .collect();
    let missing: Vec<&str> = required
        .iter()
        .copied()
        .filter(|name| !known_header.contains(name))
        .collect();
    let mut differences = Vec::new();
    if !missing.is_empty() {
        differences.push(format!("missing {}", quote_list(missing.iter().copied())));
    }
    if known_header != expected {
        differences.push("wrong column order".to_owned());
    }
    if differences.is_empty() {
        return Positions::from_header(header);
    }

    reporter.error(format!(
        "columns do not match: {}; expected {}",
        differences.join(", "),
        quote_list(expected.iter().copied())
    ));
    None
}

/// Накопитель проблем одного файла.
struct Reporter {
    file: String,
    problems: Vec<Problem>,
}

impl Reporter {
    fn new(file: &str) -> Self {
        Self {
            file: file.to_owned(),
            problems: Vec::new(),
        }
    }

    fn error(&mut self, message: impl Into<String>) {
        self.problems.push(Problem::error(self.file.clone(), message));
    }

    fn warning(&mut self, message: impl Into<String>) {
        self.problems
            .push(Problem::warning(self.file.clone(), message));
    }

    fn finish(self, summary: Option<Summary>) -> FileReport {
        FileReport {
            problems: self.problems,
            summary,
        }
    }
}

/// Одинаковые проблемы в разных строках сворачиваются в одну с числом строк:
/// ошибка в целой колонке не должна давать сотни одинаковых сообщений.
#[derive(Default)]
struct Occurrences {
    count: usize,
    first_row: usize,
}

#[derive(Default)]
struct Findings {
    errors: BTreeMap<String, Occurrences>,
    warnings: BTreeMap<String, Occurrences>,
}

impl Findings {
    fn error(&mut self, row: usize, message: String) {
        Self::add(&mut self.errors, row, message);
    }

    fn warning(&mut self, row: usize, message: String) {
        Self::add(&mut self.warnings, row, message);
    }

    fn add(map: &mut BTreeMap<String, Occurrences>, row: usize, message: String) {
        let occurrences = map.entry(message).or_default();
        if occurrences.count == 0 {
            occurrences.first_row = row;
        }
        occurrences.count += 1;
    }

    fn report(self, reporter: &mut Reporter) {
        for (message, occurrences) in self.errors {
            reporter.error(describe(&message, &occurrences));
        }
        for (message, occurrences) in self.warnings {
            reporter.warning(describe(&message, &occurrences));
        }
    }
}

fn describe(message: &str, occurrences: &Occurrences) -> String {
    if occurrences.count == 1 {
        format!("{message} (row {})", occurrences.first_row)
    } else {
        format!(
            "{message} ({} rows, first at row {})",
            occurrences.count, occurrences.first_row
        )
    }
}

pub(crate) fn is_valid_doi(value: &str) -> bool {
    let Some(rest) = value.strip_prefix("10.") else {
        return false;
    };
    let Some((registrant, suffix)) = rest.split_once('/') else {
        return false;
    };
    !registrant.is_empty()
        && registrant
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.')
        && !suffix.is_empty()
        && !value.chars().any(char::is_whitespace)
}


/// RON-массив строк в `Genus`, `Species` и `Label`.
fn parse_ron_string_array(value: &str) -> Result<Vec<String>, String> {
    ron::from_str(value).map_err(|error| error.to_string())
}

fn canonical_ron_string_array(value: &str) -> Option<String> {
    let values = parse_ron_string_array(value).ok()?;
    ron::to_string(&values).ok()
}

/// Год — четыре цифры, не равный нулю.
fn is_valid_year(value: &str) -> bool {
    value.len() == 4
        && value.bytes().all(|byte| byte.is_ascii_digit())
        && value.parse::<u16>().is_ok_and(|year| year > 0)
}

/// Месяц допускает запись с ведущим нулём или без него.
fn is_valid_month(value: &str) -> bool {
    value.bytes().all(|byte| byte.is_ascii_digit())
        && value.parse::<u8>().is_ok_and(|month| (1..=12).contains(&month))
}

/// День проверяется по календарю, включая високосные годы.
fn is_valid_day(year: &str, month: &str, day: &str) -> bool {
    if !is_valid_year(year) || !is_valid_month(month) {
        return false;
    }
    if day.is_empty() || !day.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    let (Ok(year), Ok(month), Ok(day)) = (
        year.parse::<u16>(),
        month.parse::<u8>(),
        day.parse::<u8>(),
    ) else {
        return false;
    };
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days_in_month).contains(&day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::problem::Severity;

    const TOTAL: &str =
        include_str!("../tests/data/Alvarez-Ortega1997/{Lipid=Total}{Index=1}{Name=RHA-274}.csv.txt");
    const TRIACYLGLYCEROL: &str = include_str!(
        "../tests/data/Alvarez-Ortega1997/{Lipid=Triacylglycerol}{Index=2}{Name=RHA-274}.csv.txt"
    );
    const ALVAREZ_ORTEGA_CAS8: &str = include_str!(
        "../tests/data/Alvarez-Ortega1997/{Lipid=Triacylglycerol}{Index=7}{Name=CAS-8}.csv.txt"
    );
    const TOTAL_NAME: &str = "{Lipid=Total}{Index=1}{Name=RHA-274}.csv";
    const TRIACYLGLYCEROL_NAME: &str = "{Lipid=Triacylglycerol}{Index=2}{Name=RHA-274}.csv";

    fn check(text: &str, file_name: &str) -> FileReport {
        let table = Table::parse(text).unwrap();
        check_file(file_name, file_name, &table, 0.02)
    }

    fn messages(report: &FileReport) -> Vec<&str> {
        report
            .problems
            .iter()
            .map(|problem| problem.message.as_str())
            .collect()
    }

    #[test]
    fn empty_labels_are_reported_but_not_compared_as_fatty_acid_keys() {
        let mut table = Table::parse(TOTAL).unwrap();
        // Эти строки относятся к разным кислотам, но обе метки намеренно пусты.
        table.rows[0][10].clear();
        table.rows[1][10].clear();

        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        let messages = messages(&report);

        assert!(
            messages.iter().any(|message| message.contains("column `Label` is empty")),
            "empty Label must remain an error: {messages:?}"
        );
        assert!(
            !messages.iter().any(|message| message.contains("label `` has different `FattyAcid`")),
            "empty labels must not be compared as an identity: {messages:?}"
        );
    }

    #[test]
    fn fixture_files_are_valid() {
        let total = check(TOTAL, TOTAL_NAME);
        assert!(messages(&total).is_empty(), "{:?}", messages(&total));
        let summary = total.summary.unwrap();
        assert_eq!(summary.index, "1");
        assert_eq!(summary.species, r#"["Helianthus annuus"]"#);

        let triacylglycerol = check(TRIACYLGLYCEROL, TRIACYLGLYCEROL_NAME);
        assert!(
            messages(&triacylglycerol).is_empty(),
            "{:?}",
            messages(&triacylglycerol)
        );
    }

    #[test]
    fn real_csv_with_ron_lipid_and_method_variants_is_valid() {
        let file_name = "{Lipid=Triacylglycerol}{Index=7}{Name=CAS-8}.csv";
        let report = check(ALVAREZ_ORTEGA_CAS8, file_name);
        assert!(messages(&report).is_empty(), "{:?}", messages(&report));

        let summary = report.summary.unwrap();
        assert_eq!(summary.lipid, "Triacylglycerol");
        assert_eq!(summary.index, "7");
        assert_eq!(summary.name, "CAS-8");
    }

    #[test]
    fn accepts_dot_separated_multi_part_indices() {
        let mut table = Table::parse(TOTAL).unwrap();
        for row in &mut table.rows {
            row[1] = "4.2.1.8".to_owned();
        }
        let file_name = "{Lipid=Total}{Index=4.2.1.8}{Name=RHA-274}.csv";
        let report = check_file(file_name, file_name, &table, 0.02);
        assert!(messages(&report).is_empty(), "{:?}", messages(&report));
    }

    #[test]
    fn rejects_malformed_dot_separated_indices() {
        let mut table = Table::parse(TOTAL).unwrap();
        for row in &mut table.rows {
            row[1] = "2..1".to_owned();
        }
        let file_name = "{Lipid=Total}{Index=2..1}{Name=RHA-274}.csv";
        let report = check_file(file_name, file_name, &table, 0.02);
        assert!(messages(&report)
            .iter()
            .any(|message| message.contains("dot-separated sequence of numbers")));
    }

    #[test]
    fn triacylglycerol_sum_is_checked_against_three_positions() {
        let broken = TRIACYLGLYCEROL.replace("1.662", "1.5");
        let report = check(&broken, TRIACYLGLYCEROL_NAME);
        let messages = messages(&report);
        assert_eq!(messages.len(), 1, "{messages:?}");
        assert!(messages[0].contains("Lipid `Triacylglycerol([1,2,3])`"));
        assert!(messages[0].contains("2.8350"));
        assert!(messages[0].contains("expected about 3"));
    }

    #[test]
    fn total_sum_is_checked() {
        let broken = TOTAL.replace("0.562", "0.9");
        let report = check(&broken, TOTAL_NAME);
        assert!(messages(&report)[0].contains("the sum of `Value` is 1.3340"));
    }

    #[test]
    fn stereospecific_numbers_are_forbidden_for_non_triacylglycerol_lipids() {
        let mut table = Table::parse(TOTAL).unwrap();
        table.rows[0][8] = "Total([1,2,3])".to_owned();
        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(messages(&report)
            .iter()
            .any(|message| message.contains("invalid `Lipid` value")));
    }

    #[test]
    fn triacylglycerol_requires_stereospecific_numbers_in_lipid_value() {
        let mut table = Table::parse(TRIACYLGLYCEROL).unwrap();
        for row in &mut table.rows {
            row[8] = "Triacylglycerol".to_owned();
        }
        let report = check_file("f", TRIACYLGLYCEROL_NAME, &table, 0.02);
        assert!(messages(&report)
            .iter()
            .any(|message| message.contains("must include stereospecific numbers")));
    }

    #[test]
    fn triacylglycerol_sums_are_checked_per_embedded_stereospecific_group() {
        let mut table = Table::parse(TRIACYLGLYCEROL).unwrap();
        table.rows[1][8] = "Triacylglycerol([1,3])".to_owned();
        let report = check_file("f", TRIACYLGLYCEROL_NAME, &table, 0.02);
        let messages = messages(&report);
        assert!(messages.iter().any(|message| {
            message.contains("the sum of `Value` for Lipid `Triacylglycerol([1,3])`")
                && message.contains("expected about 2")
        }));
    }

    #[test]
    fn two_position_triacylglycerol_sum_is_about_two() {
        let mut table = Table::parse(TRIACYLGLYCEROL).unwrap();
        for row in &mut table.rows {
            row[8] = "Triacylglycerol([1,3])".to_owned();
        }
        table.rows[0][12] = "1.2".to_owned();
        table.rows[1][12] = "0.8".to_owned();
        let report = check_file("f", TRIACYLGLYCEROL_NAME, &table, 0.02);
        assert!(messages(&report).is_empty(), "{:?}", messages(&report));
    }

    #[test]
    fn four_position_triacylglycerol_sum_and_tolerance_use_all_list_entries() {
        let mut table = Table::parse(TRIACYLGLYCEROL).unwrap();
        for row in &mut table.rows {
            row[8] = "Triacylglycerol([1,2,2,3])".to_owned();
        }
        // Четыре элемента в RON-списке задают целевую сумму 4 и допуск 4 * 0.02 = 0.08.
        table.rows[0][12] = "2.4".to_owned();
        table.rows[1][12] = "1.67".to_owned();
        let report = check_file("f", TRIACYLGLYCEROL_NAME, &table, 0.02);
        assert!(messages(&report).is_empty(), "{:?}", messages(&report));

        // Отклонение 0.081 уже превышает допуск 0.08.
        table.rows[1][12] = "1.681".to_owned();
        let report = check_file("f", TRIACYLGLYCEROL_NAME, &table, 0.02);
        assert!(messages(&report).iter().any(|message| {
            message.contains("the sum of `Value` for Lipid `Triacylglycerol([1,2,2,3])`")
                && message.contains("expected about 4 (tolerance 0.08)")
        }), "{:?}", messages(&report));
    }

    #[test]
    fn four_position_triacylglycerol_cell_maximum_is_four() {
        let mut table = Table::parse(TRIACYLGLYCEROL).unwrap();
        for row in &mut table.rows {
            row[8] = "Triacylglycerol([1,2,2,3])".to_owned();
        }
        table.rows[0][12] = "4".to_owned();
        table.rows[1][12] = "0".to_owned();
        let report = check_file("f", TRIACYLGLYCEROL_NAME, &table, 0.02);
        assert!(messages(&report).is_empty(), "{:?}", messages(&report));

        table.rows[0][12] = "4.001".to_owned();
        let report = check_file("f", TRIACYLGLYCEROL_NAME, &table, 0.02);
        assert!(messages(&report).iter().any(|message| {
            message.contains("`Value` 4.001 is outside 0..4")
        }), "{:?}", messages(&report));
    }

    #[test]
    fn two_position_triacylglycerol_tolerance_is_multiplied_by_two() {
        let mut table = Table::parse(TRIACYLGLYCEROL).unwrap();
        for row in &mut table.rows {
            row[8] = "Triacylglycerol([1,3])".to_owned();
        }
        // Sum 2.037 differs from target 2 by 0.037: above the base 0.02,
        // but within the scaled 0.04 tolerance for two positions.
        table.rows[0][12] = "1.2".to_owned();
        table.rows[1][12] = "0.837".to_owned();
        let report = check_file("f", TRIACYLGLYCEROL_NAME, &table, 0.02);
        assert!(
            !messages(&report).iter().any(|message| message.contains("the sum of `Value`")),
            "scaled tolerance should accept a difference of 0.037: {:?}",
            messages(&report)
        );
    }

    #[test]
    fn three_position_triacylglycerol_tolerance_is_multiplied_by_three() {
        let mut table = Table::parse(TRIACYLGLYCEROL).unwrap();
        // Existing sum is 2.997; 3.047 differs from target 3 by 0.047,
        // which is above 0.02 but within the scaled 0.06 tolerance.
        table.rows[0][12] = "1.712".to_owned();
        let report = check_file("f", TRIACYLGLYCEROL_NAME, &table, 0.02);
        assert!(
            !messages(&report).iter().any(|message| message.contains("the sum of `Value`")),
            "scaled tolerance should accept a difference of 0.047: {:?}",
            messages(&report)
        );
    }

    #[test]
    fn two_position_triacylglycerol_tolerance_rejects_values_beyond_scaled_limit() {
        let mut table = Table::parse(TRIACYLGLYCEROL).unwrap();
        for row in &mut table.rows {
            row[8] = "Triacylglycerol([1,3])".to_owned();
        }
        table.rows[0][12] = "1.2".to_owned();
        table.rows[1][12] = "0.861".to_owned(); // sum 2.061; tolerance is 0.04
        let report = check_file("f", TRIACYLGLYCEROL_NAME, &table, 0.02);
        let messages = messages(&report);
        assert!(messages.iter().any(|message| {
            message.contains("expected about 2 (tolerance 0.04)")
        }), "{messages:?}");
    }

    #[test]
    fn triacylglycerol_cell_values_may_exceed_one_but_not_position_count() {
        let accepted = TRIACYLGLYCEROL.to_owned();
        let report = check(&accepted, TRIACYLGLYCEROL_NAME);
        assert!(messages(&report).is_empty(), "{:?}", messages(&report));

        let rejected = accepted.replace("1.662", "3.1");
        let report = check(&rejected, TRIACYLGLYCEROL_NAME);
        assert!(messages(&report)
            .iter()
            .any(|message| message.contains("`Value` 3.1 is outside 0..3")));
    }

    #[test]
    fn index_must_be_the_same_in_every_row() {
        let mut table = Table::parse(TOTAL).unwrap();
        table.rows[1][1] = "2".to_owned();
        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(messages(&report)
            .iter()
            .any(|message| message.contains("column `Index` must have one value per file")));
    }

    #[test]
    fn wrong_file_name_is_reported_with_the_right_one() {
        let report = check(TOTAL, "{Lipids=Total}{Index=1}{Name=RHA-274}.csv.txt");
        assert_eq!(report.problems.len(), 1);
        assert!(report.problems[0].message.contains(TOTAL_NAME));
    }

    #[test]
    fn bad_cells_are_collapsed_per_message() {
        let mut table = Table::parse(TOTAL).unwrap();
        for row in &mut table.rows {
            row[12] = "50".to_owned();
        }
        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        let outside = report
            .problems
            .iter()
            .filter(|problem| problem.message.contains("outside 0..1"))
            .count();
        assert_eq!(outside, 1);
        assert!(report.problems[0].message.contains("rows, first at row 2"));
    }

    #[test]
    fn broken_fatty_acid_is_reported() {
        // Фикстуры используют актуальный RON-формат.
        let broken = TOTAL.replace("chain_length:20", "chain_lengt:20");
        let report = check(&broken, TOTAL_NAME);
        assert!(messages(&report)
            .iter()
            .any(|message| message.contains("`FattyAcid` of `Arachidic` is not a valid RON list")));
    }

    #[test]
    fn json_fatty_acid_is_not_valid() {
        let mut table = Table::parse(TOTAL).unwrap();
        table.rows[0][11] =
            r#"{"Carbon":18,"Indices":[{"Index":9,"Triple":false,"Parity":false}]}"#.to_owned();
        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(messages(&report)
            .iter()
            .any(|message| message.contains("is not a valid RON list")));
    }

    #[test]
    fn single_fatty_acid_is_not_a_list() {
        let mut table = Table::parse(TOTAL).unwrap();
        table.rows[0][11] = "(chain_length:18,unsaturated_bonds:[])".to_owned();
        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(messages(&report)
            .iter()
            .any(|message| message.contains("is not a valid RON list")));
    }

    #[test]
    fn mixture_of_fatty_acids_is_fine() {
        let mut table = Table::parse(TOTAL).unwrap();
        table.rows[0][10] = r#"["Oleic","Elaidic"]"#.to_owned();
        table.rows[0][11] = "[(chain_length:18,unsaturated_bonds:[(position:9,kind:Double(Cis))]),\
                            (chain_length:18,unsaturated_bonds:[(position:11,kind:Double(Trans))])]"
            .to_owned();
        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(
            !messages(&report)
                .iter()
                .any(|message| message.contains("`FattyAcid`")),
            "{:?}",
            messages(&report)
        );
    }

    #[test]
    fn empty_list_is_an_error() {
        let mut table = Table::parse(TOTAL).unwrap();
        table.rows[0][11] = "[]".to_owned();
        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(messages(&report)
            .iter()
            .any(|message| message.contains("is an empty list")));
    }

    #[test]
    fn bad_item_of_a_mixture_is_numbered() {
        let mut table = Table::parse(TOTAL).unwrap();
        table.rows[0][11] = "[(chain_length:18,unsaturated_bonds:[]),(chain_length:18,unsaturated_bonds:[(position:18,kind:Triple)])]"
            .to_owned();
        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(messages(&report)
            .iter()
            .any(|message| message.contains("(item 2) has a bond")));
    }

    #[test]
    fn empty_fatty_acid_and_empty_label_are_valid_for_unknown_components() {
        let mut table = Table::parse(TOTAL).unwrap();
        table.rows[0][10] = String::new();
        table.rows[0][11] = String::new();
        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(
            !messages(&report).iter().any(|message|
                message.contains("`FattyAcid`") || message.contains("column `Label`")),
            "{:?}",
            messages(&report)
        );
    }

    #[test]
    fn empty_fatty_acid_requires_empty_label() {
        let mut table = Table::parse(TOTAL).unwrap();
        table.rows[0][11] = String::new();
        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(
            messages(&report)
                .iter()
                .any(|message| {
                    message.contains("column `Label` must be empty when `FattyAcid` is empty")
                }),
            "{:?}",
            messages(&report)
        );
    }

    #[test]
    fn label_is_required_when_fatty_acid_is_present() {
        let mut table = Table::parse(TOTAL).unwrap();
        table.rows[0][10] = String::new();
        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(
            messages(&report)
                .iter()
                .any(|message| message.contains("column `Label` is empty")),
            "{:?}",
            messages(&report)
        );
    }

    #[test]
    fn negative_value_is_allowed_only_for_calculated() {
        let mut table = Table::parse(TOTAL).unwrap();
        table.rows[0][12] = "-0.00015".to_owned();

        for method in [
            "Calculated(External)",
            "Calculated(Internal)",
            "Calculated ( External )",
        ] {
            table.rows[0][9] = method.to_owned();
            let report = check_file("f", TOTAL_NAME, &table, 0.02);
            assert!(
                !messages(&report)
                    .iter()
                    .any(|message| message.contains("is negative") || message.contains("outside")),
                "{method}: {:?}",
                messages(&report)
            );
        }

        for method in ["Measured", "Calculated"] {
            table.rows[0][9] = method.to_owned();
            let report = check_file("f", TOTAL_NAME, &table, 0.02);
            assert!(
                messages(&report)
                    .iter()
                    .any(|message| message.contains("is negative")),
                "{method}"
            );
        }
    }

    #[test]
    fn method_column_must_contain_a_ron_enum_variant() {
        let mut table = Table::parse(TOTAL).unwrap();
        table.rows[0][9] = r#""Experimental""#.to_owned();
        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(messages(&report)
            .iter()
            .any(|message| message.contains("column `Method` is not a valid RON enum")));
    }

    #[test]
    fn calculated_value_above_one_is_still_an_error() {
        let mut table = Table::parse(TOTAL).unwrap();
        table.rows[0][9] = "Calculated(External)".to_owned();
        table.rows[0][12] = "50".to_owned();
        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(messages(&report)
            .iter()
            .any(|message| message.contains("is above 1")));
    }

    #[test]
    fn epsilon_is_a_valid_trace_value() {
        let mut table = Table::parse(TOTAL).unwrap();
        table.rows[0][12] = "EPSILON".to_owned();
        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(
            !messages(&report)
                .iter()
                .any(|message| message.contains("must be a number")),
            "{:?}",
            messages(&report)
        );

        // Только точное написание
        table.rows[0][12] = "epsilon".to_owned();
        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(messages(&report)
            .iter()
            .any(|message| message.contains("must be a number")));
    }

    #[test]
    fn genus_and_species_arrays_must_have_matching_lengths() {
        let mut table = Table::parse(TOTAL).unwrap();
        for row in &mut table.rows {
            row[5] = r#"["Helianthus","Zea"]"#.to_owned();
        }
        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(messages(&report).iter().any(|message| {
            message.contains("columns `Genus` and `Species` must have the same number of items")
        }));
    }

    #[test]
    fn month_and_day_columns_may_be_absent() {
        let csv = concat!(
            "ID,Index,Year,Genus,Species,Name,Lipid,Method,Label,FattyAcid,Value\n",
            "\"(doi:Some(\"\"10.1007/s11746-003-0677-1\"\"))\",1,2003,[],[],Oil,Total,Measured,[],[],1\n"
        );
        let table = Table::parse(csv).unwrap();
        let report = check_file(
            "f",
            "{Lipid=Total}{Index=1}{Name=Oil}.csv",
            &table,
            0.02,
        );
        assert!(messages(&report).is_empty(), "{:?}", messages(&report));
    }

    #[test]
    fn optional_group_column_is_accepted_as_plain_string() {
        let csv = concat!(
            "ID,Group,Index,Year,Genus,Species,Name,Lipid,Method,Label,FattyAcid,Value\n",
            "\"(doi:Some(\"\"10.1007/s11746-003-0677-1\"\"))\",any free-form text,1,2003,[],[],Oil,Total,Measured,[],[],1\n"
        );
        let table = Table::parse(csv).unwrap();
        let report = check_file(
            "f",
            "{Lipid=Total}{Index=1}{Name=Oil}.csv",
            &table,
            0.02,
        );
        assert!(messages(&report).is_empty(), "{:?}", messages(&report));
    }

    #[test]
    fn arbitrary_unknown_columns_are_accepted_without_affecting_known_column_checks() {
        let mut table = Table::parse(TOTAL).unwrap();
        table.header.insert(1, "CultivationCondition".to_owned());
        for row in &mut table.rows {
            row.insert(1, "open field".to_owned());
        }
        table.header.insert(5, "URL".to_owned());
        for row in &mut table.rows {
            row.insert(5, "https://example.org/source".to_owned());
        }

        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(messages(&report).is_empty(), "{:?}", messages(&report));
    }

    #[test]
    fn duplicate_group_column_is_rejected() {
        let csv = concat!(
            "ID,Index,Year,Group,Genus,Species,Name,Lipid,Method,Label,FattyAcid,Value,Group\n",
            "\"(doi:Some(\"\"10.1007/s11746-003-0677-1\"\"))\",1,2003,one,[],[],Oil,Total,Measured,[],[],1,two\n"
        );
        let table = Table::parse(csv).unwrap();
        let report = check_file(
            "f",
            "{Lipid=Total}{Index=1}{Name=Oil}.csv",
            &table,
            0.02,
        );
        assert!(messages(&report)
            .iter()
            .any(|message| message.contains("column `Group` occurs more than once")));
    }

    #[test]
    fn area_and_retention_time_columns_are_accepted_in_canonical_order() {
        let mut table = Table::parse(TOTAL).unwrap();
        let value_position = table.column_position(columns::VALUE).unwrap();
        table.header.insert(value_position, columns::AREA.to_owned());
        for (row_index, row) in table.rows.iter_mut().enumerate() {
            row.insert(value_position, format!("area-{row_index}"));
        }
        table.header.insert(value_position + 1, columns::RETENTION_TIME.to_owned());
        for (row_index, row) in table.rows.iter_mut().enumerate() {
            row.insert(value_position + 1, format!("{} min", 10 + row_index));
        }

        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(messages(&report).is_empty(), "{:?}", messages(&report));
    }

    #[test]
    fn optional_columns_must_follow_the_default_order() {
        let mut table = Table::parse(TOTAL).unwrap();
        let value_position = table.column_position(columns::VALUE).unwrap();
        table.header.insert(value_position, columns::RETENTION_TIME.to_owned());
        for row in &mut table.rows {
            row.insert(value_position, "10 min".to_owned());
        }
        table.header.insert(value_position + 1, columns::AREA.to_owned());
        for row in &mut table.rows {
            row.insert(value_position + 1, "123".to_owned());
        }

        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(messages(&report).iter().any(|message| {
            message.contains("columns do not match") && message.contains("wrong column order")
        }), "{:?}", messages(&report));
    }

    #[test]
    fn current_mixture_row_passes_array_checks() {
        let csv = concat!(
            "ID,Index,Year,Month,Day,Genus,Species,Name,Lipid,Method,Label,FattyAcid,Value\n",
            "\"(doi:Some(\"\"10.1007/s11746-003-0677-1\"\"))\",14,2003,,,\"[\"\"Olea\"\",\"\"Gossypium\"\"]\",",
            "\"[\"\"Olea europaea\"\",\"\"Gossypium sp.\"\"]\",",
            "Olive oil 25 and cottonseed oil 75,\"Triacylglycerol([1,2,3])\",Experimental,",
            "\"[\"\"Palmitic\"\"]\",",
            "\"[(chain_length:16,unsaturated_bonds:[])]\",0.223\n"
        );
        let table = Table::parse(csv).unwrap();
        let report = check_file(
            "f",
            "{Lipid=Triacylglycerol}{Index=14}{Name=Olive oil 25 and cottonseed oil 75}.csv",
            &table,
            1.0,
        );
        assert!(messages(&report).is_empty(), "{:?}", messages(&report));
    }

    #[test]
    fn label_and_fatty_acid_array_lengths_must_match() {
        let mut table = Table::parse(TOTAL).unwrap();
        table.rows[0][10] = r#"["Only one label"]"#.to_owned();
        table.rows[0][11] =
            "[(chain_length:16,unsaturated_bonds:[]),(chain_length:18,unsaturated_bonds:[])]"
                .to_owned();
        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(messages(&report).iter().any(|message| {
            message.contains("columns `Label` and `FattyAcid` must have the same number of items")
        }));
    }

    #[test]
    fn internal_ids_may_vary_within_a_file_and_are_listed_in_filename() {
        let mut table = Table::parse(TOTAL).unwrap();
        let id_position = table.column_position(columns::ID).unwrap();
        table.rows[0][id_position] = r#"(internal:(name:"Chromatek",index:980))"#.to_owned();
        table.rows[1][id_position] = r#"(internal:(name:"Chromatek",index:981))"#.to_owned();
        let file_name = "{Lipid=Total}{Id=980}{Id=981}{Index=1}{Name=RHA-274}.csv";
        let report = check_file("f", file_name, &table, 0.02);
        assert!(messages(&report).is_empty(), "{:?}", messages(&report));
    }

    #[test]
    fn different_doi_ids_within_a_file_are_an_error() {
        let mut table = Table::parse(TOTAL).unwrap();
        let id_position = table.column_position(columns::ID).unwrap();
        table.rows[0][id_position] = r#"(doi:"10.1007/a")"#.to_owned();
        table.rows[1][id_position] = r#"(doi:"10.1007/b")"#.to_owned();
        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(messages(&report)
            .iter()
            .any(|message| message.contains("ID.doi` must have one value per file")));
    }

    #[test]
    fn internal_and_doi_can_be_present_together() {
        let mut table = Table::parse(TOTAL).unwrap();
        let id_position = table.column_position(columns::ID).unwrap();
        table.rows[0][id_position] = id::both("Chromatek", 980, "10.1007/s11746-003-0677-1").render();
        table.rows[1][id_position] = id::both("Chromatek", 981, "10.1007/s11746-003-0677-1").render();
        let file_name = "{Lipid=Total}{Id=980}{Id=981}{Index=1}{Name=RHA-274}.csv";
        let report = check_file("f", file_name, &table, 0.02);
        assert!(messages(&report).is_empty(), "{:?}", messages(&report));
    }

    #[test]
    fn year_month_and_day_validation() {
        assert!(is_valid_year("1997"));
        assert!(!is_valid_year("97"));
        assert!(!is_valid_year("0000"));
        assert!(is_valid_month("08"));
        assert!(is_valid_month("8"));
        assert!(!is_valid_month("13"));
        assert!(is_valid_day("2024", "02", "29"));
        assert!(!is_valid_day("2023", "02", "29"));
        assert!(!is_valid_day("1997", "13", "01"));
        assert!(!is_valid_day("1997", "08", "32"));
    }

    #[test]
    fn day_values_may_vary_within_a_file() {
        let mut table = Table::parse(TOTAL).unwrap();
        for row in &mut table.rows {
            row[3] = "02".to_owned(); // Month
        }
        table.rows[0][4] = "24".to_owned(); // Day
        table.rows[1][4] = "26".to_owned();
        table.rows[2][4] = "26".to_owned();

        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(messages(&report).is_empty(), "{:?}", messages(&report));
    }

    #[test]
    fn day_requires_month_and_month_requires_year() {
        let mut table = Table::parse(TOTAL).unwrap();
        for row in &mut table.rows {
            row[4] = "1".to_owned();
            row[3].clear();
            row[2].clear();
        }
        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(messages(&report).iter().any(|message| message.contains("column `Year` is empty")));
        assert!(messages(&report).iter().any(|message| message.contains("`Day` requires `Month`")));

        for row in &mut table.rows {
            row[3] = "08".to_owned();
        }
        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(messages(&report).iter().any(|message| message.contains("`Month` requires `Year`")));

        for row in &mut table.rows {
            row[2] = "1997".to_owned();
            row[4] = "01".to_owned();
        }
        let report = check_file("f", TOTAL_NAME, &table, 0.02);
        assert!(messages(&report).is_empty(), "{:?}", messages(&report));
    }

    #[test]
    fn dois() {
        assert!(is_valid_doi("10.1007/s11745-997-0106-0"));
        assert!(!is_valid_doi("https://doi.org/10.1007/x"));
        assert!(!is_valid_doi("10.1007"));
        assert!(!is_valid_doi("10.1007/a b"));
    }
}

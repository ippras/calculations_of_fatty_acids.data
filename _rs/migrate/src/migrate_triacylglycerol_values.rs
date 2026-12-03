//! Временная миграция старой шкалы `Value` для `Triacylglycerol`.
//!
//! Каждое числовое значение умножается на число стереоспецифических позиций:
//! `Triacylglycerol([1,3])` — на 2, `Triacylglycerol([1,2,3])` — на 3,
//! `Triacylglycerol([1,2,2,3])` — на 4.
//! Остальные липиды, пустые значения и `EPSILON` не меняются.
//!
//! Команда намеренно не пытается определить, была ли миграция уже выполнена:
//! перед повторным запуском необходимо восстановить резервную копию.

use crate::{
    catalog::{self, FileEntry},
    columns, fix,
    lipid,
    problem::Problem,
    table::Table,
};
use std::{fs, path::Path};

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
                format!("cannot parse csv: {error}"),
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
                format!("cannot write migrated values: {error}"),
            )),
        },
        Err(error) => report.problems.push(Problem::error(
            &file.relative,
            format!("cannot migrate values: {error}"),
        )),
    }
}

/// Масштабирует таблицу целиком в памяти. При любой ошибке исходная таблица
/// остаётся неизменной.
fn migrate_table(table: &mut Table) -> Result<bool, String> {
    let lipid_position = unique_column(table, columns::LIPID)?;
    let value_position = unique_column(table, columns::VALUE)?;
    let mut replacements = Vec::new();

    for (row_index, row) in table.rows.iter().enumerate() {
        let lipid_text = row[lipid_position].trim();
        let parsed = lipid::parse(lipid_text).map_err(|error| {
            format!("invalid `{}` at row {}: {error}", columns::LIPID, row_index + 2)
        })?;
        let multiplier = parsed
            .stereospecific_numbers
            .as_ref()
            .map(Vec::len)
            .unwrap_or(1);
        if multiplier <= 1 {
            continue;
        }

        let value_text = row[value_position].trim();
        if value_text.is_empty() || value_text == columns::TRACE_VALUE {
            continue;
        }
        let scaled = multiply_decimal(value_text, multiplier).map_err(|error| {
            format!(
                "invalid `{}` at row {} (`{value_text}`): {error}",
                columns::VALUE,
                row_index + 2
            )
        })?;
        if scaled != value_text {
            replacements.push((row_index, scaled));
        }
    }

    if replacements.is_empty() {
        return Ok(false);
    }
    for (row_index, value) in replacements {
        table.rows[row_index][value_position] = value;
    }
    Ok(true)
}

fn unique_column(table: &Table, name: &str) -> Result<usize, String> {
    let positions: Vec<usize> = table
        .header
        .iter()
        .enumerate()
        .filter_map(|(index, column)| (column.as_str() == name).then_some(index))
        .collect();
    match positions.as_slice() {
        [position] => Ok(*position),
        [] => Err(format!("missing column `{name}`")),
        _ => Err(format!("column `{name}` occurs more than once")),
    }
}

/// Точное умножение десятичного текста на небольшое целое число: не создаёт
/// артефактов `f64` вроде `0.30000000000000004` и сохраняет корректность для
/// десятичной записи с экспонентой.
fn multiply_decimal(value: &str, multiplier: usize) -> Result<String, String> {
    if multiplier == 0 {
        return Err("multiplier must be positive".to_owned());
    }
    let parsed = value
        .parse::<f64>()
        .map_err(|_| "expected a number".to_owned())?;
    if !parsed.is_finite() {
        return Err("number must be finite".to_owned());
    }
    if multiplier == 1 {
        return Ok(value.to_owned());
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

    let first_nonzero = digits.iter().position(|digit| *digit != 0);
    let Some(first_nonzero) = first_nonzero else {
        return Ok("0".to_owned());
    };
    digits.drain(..first_nonzero);
    let digits: String = digits.into_iter().map(|digit| char::from(b'0' + digit)).collect();
    let fraction_len = i32::try_from(fraction.len())
        .map_err(|_| "decimal value is too long".to_owned())?;
    let scale = exponent - fraction_len;

    let mut result = if scale >= 0 {
        let zeros = usize::try_from(scale).map_err(|_| "decimal exponent is too large".to_owned())?;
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

    #[test]
    fn multiplies_decimals_exactly() {
        assert_eq!(multiply_decimal("0.15", 2).unwrap(), "0.3");
        assert_eq!(multiply_decimal("0.554", 3).unwrap(), "1.662");
        assert_eq!(multiply_decimal("1.20", 3).unwrap(), "3.6");
        assert_eq!(multiply_decimal("-0.125", 2).unwrap(), "-0.25");
        assert_eq!(multiply_decimal("1.2e-3", 2).unwrap(), "0.0024");
        assert_eq!(multiply_decimal("1e2", 3).unwrap(), "300");
        assert_eq!(multiply_decimal("0.000", 3).unwrap(), "0");
    }

    #[test]
    fn scales_only_triacylglycerol_rows() {
        let mut table = Table::parse(concat!(
            "Lipid,Value\n",
            "Total,0.5\n",
            "\"Triacylglycerol([1,3])\",0.125\n",
            "\"Triacylglycerol([1,2,3])\",0.2\n",
            "\"Triacylglycerol([1,2,3])\",EPSILON\n",
            "\"Triacylglycerol([1,2,3])\",\n",
        ))
        .unwrap();

        assert!(migrate_table(&mut table).unwrap());
        assert_eq!(table.rows[0][1], "0.5");
        assert_eq!(table.rows[1][1], "0.25");
        assert_eq!(table.rows[2][1], "0.6");
        assert_eq!(table.rows[3][1], "EPSILON");
        assert_eq!(table.rows[4][1], "");
    }

    #[test]
    fn invalid_value_does_not_partially_modify_table() {
        let mut table = Table::parse(concat!(
            "Lipid,Value\n",
            "\"Triacylglycerol([1,3])\",0.5\n",
            "\"Triacylglycerol([1,3])\",not-a-number\n",
        ))
        .unwrap();
        let original = table.clone();
        assert!(migrate_table(&mut table).is_err());
        assert_eq!(table, original);
    }

    #[test]
    fn leaves_single_position_triacylglycerol_unchanged() {
        let mut table = Table::parse("Lipid,Value\n\"Triacylglycerol([2])\",0.75\n").unwrap();
        assert!(!migrate_table(&mut table).unwrap());
        assert_eq!(table.rows[0][1], "0.75");
    }

    #[test]
    fn rejects_missing_or_duplicate_columns() {
        let mut missing = Table::parse("Lipid\nTotal\n").unwrap();
        assert!(migrate_table(&mut missing).unwrap_err().contains("missing column `Value`"));

        let mut duplicate = Table::parse("Lipid,Value,Value\nTotal,0.5,0.5\n").unwrap();
        assert!(migrate_table(&mut duplicate)
            .unwrap_err()
            .contains("column `Value` occurs more than once"));
    }
}

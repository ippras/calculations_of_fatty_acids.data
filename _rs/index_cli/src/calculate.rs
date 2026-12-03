//! Расчёт отсутствующих стереоспецифических блоков триацилглицеролов.
//!
//! `--calculate-sn13`:
//!   Value([1,3]) = Value([1,2,3]) - Value([2])
//!
//! `--calculate-sn123`:
//!   Value([1,2,3]) = Value([1]) + Value([2]) + Value([3])
//!
//! Значения хранятся в масштабе количества стереоспецифических позиций:
//! одна позиция — около 1, две — около 2, три — около 3. Поэтому формулы
//! работают с суммами вкладов и не усредняют их.
//!
//! Если для одного блока доступны несколько методов, выбирается наиболее
//! авторитетный источник: Experimental > Calculated(Internal) >
//! Calculated(External). О неоднозначности сообщается предупреждением.
//! Перезаписываются исключительно строки Calculated(External).

use crate::{
    catalog::{self, FileEntry},
    columns,
    fix,
    lipid,
    method,
    problem::Problem,
    table::Table,
};
use std::{
    collections::{BTreeSet, HashSet},
    fs,
    path::Path,
};

const CALCULATED_EXTERNAL: &str = "Calculated(External)";
const CALCULATED_INTERNAL: &str = "Calculated(Internal)";
const EXPERIMENTAL: &str = "Experimental";

#[derive(Default)]
pub struct CalculationReport {
    pub changed: Vec<String>,
    pub problems: Vec<Problem>,
}

#[derive(Clone, Copy)]
enum Calculation {
    Sn13,
    Sn123,
}

#[derive(Clone, Copy)]
struct ColumnPositions {
    lipid: usize,
    method: usize,
    value: usize,
}

#[derive(Default)]
struct CalculationResult {
    changed: bool,
    warnings: Vec<String>,
}

pub fn apply_sn13(root: &Path) -> CalculationReport {
    apply(root, Calculation::Sn13)
}

pub fn apply_sn123(root: &Path) -> CalculationReport {
    apply(root, Calculation::Sn123)
}

fn apply(root: &Path, calculation: Calculation) -> CalculationReport {
    let mut report = CalculationReport::default();
    for directory in catalog::scan(root, &mut report.problems) {
        for file in &directory.csv_files {
            calculate_file(file, calculation, &mut report);
        }
    }
    report
}

fn calculate_file(file: &FileEntry, calculation: Calculation, report: &mut CalculationReport) {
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

    let result = match calculation {
        Calculation::Sn13 => calculate_sn13(&mut table),
        Calculation::Sn123 => calculate_sn123(&mut table),
    };
    match result {
        Ok(result) => {
            for warning in result.warnings {
                report
                    .problems
                    .push(Problem::warning(&file.relative, warning));
            }
            if result.changed {
                match fix::write_table(&file.path, &table) {
                    Ok(()) => report.changed.push(file.relative.clone()),
                    Err(error) => report.problems.push(Problem::error(
                        &file.relative,
                        format!("cannot write calculated rows: {error}"),
                    )),
                }
            }
        }
        Err(error) => report
            .problems
            .push(Problem::error(&file.relative, error)),
    }
}

fn calculate_sn13(table: &mut Table) -> Result<CalculationResult, String> {
    let positions = column_positions(table)?;
    let infos = collect_triacylglycerol_rows(table, positions)?;
    let mut result = CalculationResult::default();
    if infos.is_empty() {
        return Ok(result);
    }

    let mut identities = Vec::new();
    let mut seen_identities = HashSet::new();
    for info in &infos {
        if (info.numbers == [1, 2, 3] || info.numbers == [2] || info.numbers == [1, 3])
            && seen_identities.insert(info.identity.clone())
        {
            identities.push(info.identity.clone());
        }
    }

    let mut generated_rows = Vec::new();
    let mut generated_identities = HashSet::new();

    for identity in identities {
        let target_rows = rows_for(&infos, &identity, &[1, 3]);
        let target_selection = select_preferred_row(
            table,
            positions,
            &infos,
            &target_rows,
            "Triacylglycerol([1,3])",
            &identity,
            &mut result.warnings,
        );
        let has_protected_target = target_rows.iter().any(|row_index| {
            is_protected_method(&infos[*row_index].parsed_method)
        });
        let external_targets: Vec<usize> = target_rows
            .iter()
            .copied()
            .filter(|row_index| infos[*row_index].parsed_method.is_calculated_external())
            .collect();

        // Experimental/Internal запрещают создание нового внешнего блока.
        // Но уже существующий Calculated(External) можно и нужно пересчитать.
        if has_protected_target && external_targets.is_empty() {
            let _ = target_selection;
            continue;
        }

        let total_rows = rows_for(&infos, &identity, &[1, 2, 3]);
        let Some(total_index) = select_preferred_row(
            table,
            positions,
            &infos,
            &total_rows,
            "Triacylglycerol([1,2,3])",
            &identity,
            &mut result.warnings,
        ) else {
            continue;
        };

        let sn2_rows = rows_for(&infos, &identity, &[2]);
        let sn2_index = select_preferred_row(
            table,
            positions,
            &infos,
            &sn2_rows,
            "Triacylglycerol([2])",
            &identity,
            &mut result.warnings,
        );

        let total_value = Decimal::parse(&table.rows[total_index][positions.value]);
        let sn2_value = sn2_index
            .and_then(|row_index| Decimal::parse(&table.rows[row_index][positions.value]))
            .unwrap_or(Decimal::ZERO);

        let mut calculated_row = table.rows[total_index].clone();
        calculated_row[positions.lipid] = lipid::render_triacylglycerol(&[1, 3]);
        calculated_row[positions.method] = method::calculated_external();
        calculated_row[positions.value] = match total_value {
            Some(total) => total
                .checked_sub(sn2_value)
                .ok_or_else(|| {
                    format!(
                        "cannot calculate `Value` for `Triacylglycerol([1,3])`: decimal precision or range exceeded ({})",
                        describe_identity(table, positions, &identity)
                    )
                })?
                .render(),
            // Сохраняем поведение прежнего add_sn13.py: пустой/нечисловой
            // источник [1,2,3] даёт пустой результат.
            None => String::new(),
        };
        generated_rows.push(calculated_row);
        generated_identities.insert(identity);
    }

    if generated_rows.is_empty() {
        return Ok(result);
    }

    let external_indices: HashSet<usize> = infos
        .iter()
        .filter(|info| {
            info.numbers == [1, 3]
                && info.parsed_method.is_calculated_external()
                && generated_identities.contains(&info.identity)
        })
        .map(|info| info.row_index)
        .collect();
    table.rows = std::mem::take(&mut table.rows)
        .into_iter()
        .enumerate()
        .filter_map(|(row_index, row)| (!external_indices.contains(&row_index)).then_some(row))
        .collect();
    table.rows.extend(generated_rows);
    result.changed = true;
    Ok(result)
}

fn calculate_sn123(table: &mut Table) -> Result<CalculationResult, String> {
    let positions = column_positions(table)?;
    let infos = collect_triacylglycerol_rows(table, positions)?;
    let mut result = CalculationResult::default();
    if infos.is_empty() {
        return Ok(result);
    }

    let mut identities = Vec::new();
    let mut seen_identities = HashSet::new();
    for info in &infos {
        if matches!(info.numbers.as_slice(), [1] | [2] | [3] | [1, 2, 3])
            && seen_identities.insert(info.identity.clone())
        {
            identities.push(info.identity.clone());
        }
    }

    let mut generated_rows = Vec::new();
    let mut generated_identities = HashSet::new();

    for identity in identities {
        let target_rows = rows_for(&infos, &identity, &[1, 2, 3]);
        let _target_selection = select_preferred_row(
            table,
            positions,
            &infos,
            &target_rows,
            "Triacylglycerol([1,2,3])",
            &identity,
            &mut result.warnings,
        );
        let has_protected_target = target_rows.iter().any(|row_index| {
            is_protected_method(&infos[*row_index].parsed_method)
        });
        let external_targets: Vec<usize> = target_rows
            .iter()
            .copied()
            .filter(|row_index| infos[*row_index].parsed_method.is_calculated_external())
            .collect();

        if has_protected_target && external_targets.is_empty() {
            continue;
        }

        let mut values = Vec::with_capacity(3);
        let mut template_index = None;
        for position in 1..=3u8 {
            let position_numbers = [position];
            let candidates = rows_for(&infos, &identity, &position_numbers);
            let selected = select_preferred_row(
                table,
                positions,
                &infos,
                &candidates,
                &format!("Triacylglycerol([{position}])"),
                &identity,
                &mut result.warnings,
            );
            if let Some(selected) = selected {
                template_index.get_or_insert(selected);
                values.push(
                    Decimal::parse(&table.rows[selected][positions.value])
                        .unwrap_or(Decimal::ZERO),
                );
            } else {
                values.push(Decimal::ZERO);
            }
        }

        let Some(template_index) = template_index else {
            // Нет ни одной исходной позиции с поддерживаемым методом.
            continue;
        };
        let sum = values
            .into_iter()
            .try_fold(Decimal::ZERO, Decimal::checked_add)
            .ok_or_else(|| {
                format!(
                    "cannot calculate `Triacylglycerol([1,2,3])`: decimal precision or range exceeded ({})",
                    describe_identity(table, positions, &identity)
                )
            })?;
        let mut calculated_row = table.rows[template_index].clone();
        calculated_row[positions.lipid] = lipid::render_triacylglycerol(&[1, 2, 3]);
        calculated_row[positions.method] = method::calculated_external();
        calculated_row[positions.value] = sum.render();
        generated_rows.push(calculated_row);
        generated_identities.insert(identity);
    }

    if generated_rows.is_empty() {
        return Ok(result);
    }

    let external_indices: HashSet<usize> = infos
        .iter()
        .filter(|info| {
            info.numbers == [1, 2, 3]
                && info.parsed_method.is_calculated_external()
                && generated_identities.contains(&info.identity)
        })
        .map(|info| info.row_index)
        .collect();
    table.rows = std::mem::take(&mut table.rows)
        .into_iter()
        .enumerate()
        .filter_map(|(row_index, row)| (!external_indices.contains(&row_index)).then_some(row))
        .collect();
    table.rows.extend(generated_rows);
    result.changed = true;
    Ok(result)
}

fn rows_for(
    infos: &[TriacylglycerolRow],
    identity: &[String],
    numbers: &[u8],
) -> Vec<usize> {
    infos
        .iter()
        .filter(|info| info.identity.as_slice() == identity && info.numbers.as_slice() == numbers)
        .map(|info| info.row_index)
        .collect()
}

/// Выбирает строку по приоритету Method. При нескольких кандидатах добавляет
/// предупреждение и детерминированно выбирает первую строку лучшего метода.
fn select_preferred_row(
    table: &Table,
    positions: ColumnPositions,
    infos: &[TriacylglycerolRow],
    candidates: &[usize],
    lipid_value: &str,
    identity: &[String],
    warnings: &mut Vec<String>,
) -> Option<usize> {
    if candidates.is_empty() {
        return None;
    }

    let methods: BTreeSet<&str> = candidates
        .iter()
        .map(|row_index| infos[*row_index].method.as_str())
        .collect();
    let selected = candidates
        .iter()
        .filter_map(|row_index| {
            method_priority(&infos[*row_index].parsed_method)
                .map(|priority| (priority, *row_index))
        })
        .min_by_key(|(priority, _)| *priority)
        .map(|(_, row_index)| row_index);

    if candidates.len() > 1 {
        let methods_text = methods
            .iter()
            .map(|method| if method.is_empty() { "(empty)" } else { method })
            .collect::<Vec<_>>()
            .join(", ");
        let selected_method = selected
            .map(|row_index| infos[row_index].method.as_str())
            .unwrap_or("none");
        warnings.push(format!(
            "multiple rows for `{lipid_value}` with the same metadata (Methods: {methods_text}); using `{selected_method}` by priority Experimental > Calculated(Internal) > Calculated(External){}",
            describe_identity(table, positions, identity)
        ));
    }

    if selected.is_none() {
        warnings.push(format!(
            "no supported Method for `{lipid_value}`; expected Experimental, Calculated(Internal), or Calculated(External){}",
            describe_identity(table, positions, identity)
        ));
    }
    selected
}

fn method_priority(method: &method::Parsed) -> Option<u8> {
    if method.is_experimental() {
        Some(0)
    } else if method.is_calculated_internal() {
        Some(1)
    } else if method.is_calculated_external() {
        Some(2)
    } else {
        None
    }
}

fn describe_identity(table: &Table, positions: ColumnPositions, identity: &[String]) -> String {
    let mut values = Vec::new();
    let mut identity_index = 0;
    for (column_index, column) in table.header.iter().enumerate() {
        if [positions.lipid, positions.method, positions.value].contains(&column_index) {
            continue;
        }
        let value = identity.get(identity_index).map(String::as_str).unwrap_or("");
        identity_index += 1;
        if !value.is_empty() {
            values.push(format!("{column}={value}"));
        }
    }
    if values.is_empty() {
        String::new()
    } else {
        format!(" [{}]", values.join(", "))
    }
}

struct TriacylglycerolRow {
    row_index: usize,
    identity: Vec<String>,
    numbers: Vec<u8>,
    method: String,
    parsed_method: method::Parsed,
}

fn collect_triacylglycerol_rows(
    table: &Table,
    positions: ColumnPositions,
) -> Result<Vec<TriacylglycerolRow>, String> {
    let mut infos = Vec::new();
    for (row_index, row) in table.rows.iter().enumerate() {
        let lipid_text = row[positions.lipid].trim();
        // Значение всегда разбирается как RON enum; строки других липидов
        // не участвуют в расчёте после успешного разбора.
        let parsed = lipid::parse(lipid_text).map_err(|error| {
            format!(
                "invalid `{}` at row {}: {error}",
                columns::LIPID,
                row_index + 2
            )
        })?;
        if parsed.name != lipid::TRIACYLGLYCEROL {
            continue;
        }
        let numbers = parsed
            .stereospecific_numbers
            .expect("Triacylglycerol parsing requires stereospecific numbers");
        let method_value = row[positions.method].trim();
        let parsed_method = method::parse(method_value).map_err(|error| {
            format!(
                "invalid `{}` at row {}: {error}",
                columns::METHOD,
                row_index + 2
            )
        })?;
        infos.push(TriacylglycerolRow {
            row_index,
            identity: identity_key(row, positions),
            numbers,
            method: method_value.to_owned(),
            parsed_method,
        });
    }
    Ok(infos)
}

fn identity_key(row: &[String], positions: ColumnPositions) -> Vec<String> {
    row.iter()
        .enumerate()
        .filter_map(|(index, value)| {
            (![
                positions.lipid,
                positions.method,
                positions.value,
            ]
            .contains(&index))
            .then_some(value.trim().to_owned())
        })
        .collect()
}

fn is_protected_method(method: &method::Parsed) -> bool {
    method.is_experimental() || method.is_calculated_internal()
}

fn column_positions(table: &Table) -> Result<ColumnPositions, String> {
    Ok(ColumnPositions {
        lipid: unique_column(table, columns::LIPID)?,
        method: unique_column(table, columns::METHOD)?,
        value: unique_column(table, columns::VALUE)?,
    })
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

// Небольшая точная десятичная арифметика без промежуточного f64.
// coeff / 10^scale — значение Decimal. Диапазон i128 намеренно проверяется:
// при переполнении расчёт завершается ошибкой и исходный CSV не перезаписывается.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Decimal {
    coefficient: i128,
    scale: u32,
}

impl Decimal {
    const ZERO: Self = Self {
        coefficient: 0,
        scale: 0,
    };

    fn parse(value: &str) -> Option<Self> {
        let cleaned = value.trim().replace(' ', "").replace(',', ".");
        if cleaned.is_empty() {
            return None;
        }
        let (mantissa, exponent) = match cleaned.find(|character| character == 'e' || character == 'E') {
            Some(position) => (
                &cleaned[..position],
                cleaned[position + 1..].parse::<i32>().ok()?,
            ),
            None => (cleaned.as_str(), 0),
        };
        let (negative, mantissa) = match mantissa.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, mantissa.strip_prefix('+').unwrap_or(mantissa)),
        };

        let mut digits = String::new();
        let mut fractional_digits = 0u32;
        let mut after_decimal_point = false;
        let mut has_digit = false;
        for character in mantissa.chars() {
            match character {
                '0'..='9' => {
                    digits.push(character);
                    has_digit = true;
                    if after_decimal_point {
                        fractional_digits = fractional_digits.checked_add(1)?;
                    }
                }
                '.' if !after_decimal_point => after_decimal_point = true,
                _ => return None,
            }
        }
        if !has_digit {
            return None;
        }
        let mut coefficient = digits.parse::<i128>().ok()?;
        if negative {
            coefficient = coefficient.checked_neg()?;
        }

        let mut scale = fractional_digits as i64 - i64::from(exponent);
        if scale < 0 {
            let multiplier = pow10((-scale) as u32)?;
            coefficient = coefficient.checked_mul(multiplier)?;
            scale = 0;
        }
        if scale > 38 {
            return None;
        }
        Some(Self {
            coefficient,
            scale: scale as u32,
        }
        .normalized())
    }

    fn checked_add(self, other: Self) -> Option<Self> {
        let scale = self.scale.max(other.scale);
        let left = self.coefficient.checked_mul(pow10(scale - self.scale)?)?;
        let right = other.coefficient.checked_mul(pow10(scale - other.scale)?)?;
        Some(Self {
            coefficient: left.checked_add(right)?,
            scale,
        }
        .normalized())
    }

    fn checked_sub(self, other: Self) -> Option<Self> {
        let scale = self.scale.max(other.scale);
        let left = self.coefficient.checked_mul(pow10(scale - self.scale)?)?;
        let right = other.coefficient.checked_mul(pow10(scale - other.scale)?)?;
        Some(Self {
            coefficient: left.checked_sub(right)?,
            scale,
        }
        .normalized())
    }

    fn render(self) -> String {
        let rendered = trim_decimal_zeros(&place_decimal_point(
            &self.coefficient.unsigned_abs().to_string(),
            self.scale as usize,
        ));
        if self.coefficient < 0 && rendered != "0" {
            format!("-{rendered}")
        } else {
            rendered
        }
    }

    fn normalized(mut self) -> Self {
        if self.coefficient == 0 {
            return Self::ZERO;
        }
        while self.scale > 0 && self.coefficient % 10 == 0 {
            self.coefficient /= 10;
            self.scale -= 1;
        }
        self
    }
}

fn pow10(exponent: u32) -> Option<i128> {
    10i128.checked_pow(exponent)
}

fn place_decimal_point(digits: &str, scale: usize) -> String {
    if scale == 0 {
        return digits.to_owned();
    }
    if digits.len() > scale {
        let split = digits.len() - scale;
        format!("{}.{}", &digits[..split], &digits[split..])
    } else {
        format!("0.{}{}", "0".repeat(scale - digits.len()), digits)
    }
}

fn trim_decimal_zeros(value: &str) -> String {
    if !value.contains('.') {
        return value.to_owned();
    }
    let trimmed = value.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-" {
        "0".to_owned()
    } else {
        trimmed.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = "ID,Index,Year,Name,Lipid,Method,Label,FattyAcid,Value\n";

    fn parse_rows(body: &str) -> Table {
        Table::parse(&format!("{HEADER}{body}")).unwrap()
    }

    fn lipid_rows(table: &Table, lipid_value: &str) -> Vec<&Vec<String>> {
        let lipid_position = table.column_position(columns::LIPID).unwrap();
        table
            .rows
            .iter()
            .filter(|row| row[lipid_position] == lipid_value)
            .collect()
    }

    #[test]
    fn calculates_sn13_by_subtracting_one_position_from_three_position_sum() {
        let mut table = parse_rows(concat!(
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([1,2,3])\",Experimental,L1,FA1,2.4\n",
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([2])\",Experimental,L1,FA1,0.6\n",
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([1,3])\",Calculated(External),L1,FA1,999\n",
        ));
        assert!(calculate_sn13(&mut table).unwrap().changed);
        let rows = lipid_rows(&table, "Triacylglycerol([1,3])");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0][5], CALCULATED_EXTERNAL);
        assert_eq!(rows[0][8], "1.8");
        assert_eq!(table.rows.len(), 3);
    }

    #[test]
    fn sn13_does_not_replace_experimental_or_internal_block() {
        for protected_method in [EXPERIMENTAL, CALCULATED_INTERNAL] {
            let csv = format!(
                r#""(internal:(name:""Test"",index:10))",1,1997,Oil,"Triacylglycerol([1,2,3])",Experimental,L1,FA1,2.4
"(internal:(name:""Test"",index:10))",1,1997,Oil,"Triacylglycerol([2])",Experimental,L1,FA1,0.6
"(internal:(name:""Test"",index:10))",1,1997,Oil,"Triacylglycerol([1,3])",{protected_method},L1,FA1,1.4
"#,
                protected_method = protected_method,
            );
            let mut table = parse_rows(&csv);
            assert!(!calculate_sn13(&mut table).unwrap().changed);
            assert_eq!(lipid_rows(&table, "Triacylglycerol([1,3])")[0][8], "1.4");
        }
    }

    #[test]
    fn sn13_selects_each_operand_independently_of_the_other_operand_method() {
        let mut table = parse_rows(concat!(
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([1,2,3])\",Experimental,L1,FA1,2.7\n",
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([2])\",Calculated(Internal),L1,FA1,0.8\n",
        ));
        assert!(calculate_sn13(&mut table).unwrap().changed);
        assert_eq!(lipid_rows(&table, "Triacylglycerol([1,3])")[0][8], "1.9");
    }

    #[test]
    fn sn13_prefers_experimental_for_each_operand_independently() {
        let mut table = parse_rows(concat!(
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([1,2,3])\",Calculated(Internal),L1,FA1,2.4\n",
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([1,2,3])\",Experimental,L1,FA1,2.7\n",
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([2])\",Calculated(Internal),L1,FA1,0.8\n",
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([2])\",Experimental,L1,FA1,0.6\n",
        ));
        let result = calculate_sn13(&mut table).unwrap();
        assert!(result.changed);
        assert_eq!(lipid_rows(&table, "Triacylglycerol([1,3])")[0][8], "2.1");
        assert!(result.warnings.iter().any(|warning| warning.contains("Experimental")));
    }

    #[test]
    fn sn13_missing_sn2_is_zero_and_missing_total_value_stays_empty() {
        let mut table = parse_rows(
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([1,2,3])\",Experimental,L1,FA1,2.4\n",
        );
        calculate_sn13(&mut table).unwrap();
        assert_eq!(lipid_rows(&table, "Triacylglycerol([1,3])")[0][8], "2.4");

        let mut empty_total = parse_rows(
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([1,2,3])\",Experimental,L1,FA1,\n",
        );
        calculate_sn13(&mut empty_total).unwrap();
        assert_eq!(lipid_rows(&empty_total, "Triacylglycerol([1,3])")[0][8], "");
    }

    #[test]
    fn calculates_sn123_by_summing_the_three_position_values() {
        let mut table = parse_rows(concat!(
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([1])\",Experimental,L1,FA1,0.3\n",
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([2])\",Calculated(Internal),L1,FA1,0.6\n",
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([3])\",Experimental,L1,FA1,0.9\n",
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([1,2,3])\",Calculated(External),L1,FA1,999\n",
        ));
        assert!(calculate_sn123(&mut table).unwrap().changed);
        let rows = lipid_rows(&table, "Triacylglycerol([1,2,3])");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0][5], CALCULATED_EXTERNAL);
        assert_eq!(rows[0][8], "1.8");
    }

    #[test]
    fn sn123_skips_experimental_and_internal_blocks() {
        for protected_method in [EXPERIMENTAL, CALCULATED_INTERNAL] {
            let csv = format!(
                r#""(internal:(name:""Test"",index:10))",1,1997,Oil,"Triacylglycerol([1])",Experimental,L1,FA1,0.3
"(internal:(name:""Test"",index:10))",1,1997,Oil,"Triacylglycerol([1,2,3])",{protected_method},L1,FA1,0.3
"#,
                protected_method = protected_method,
            );
            let mut table = parse_rows(&csv);
            assert!(!calculate_sn123(&mut table).unwrap().changed);
            assert_eq!(lipid_rows(&table, "Triacylglycerol([1,2,3])")[0][8], "0.3");
        }
    }

    #[test]
    fn sn123_recalculates_external_row_but_preserves_experimental_row() {
        let mut table = parse_rows(concat!(
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([1])\",Experimental,L1,FA1,0.3\n",
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([2])\",Experimental,L1,FA1,0.6\n",
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([3])\",Experimental,L1,FA1,0.9\n",
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([1,2,3])\",Experimental,L1,FA1,0.6\n",
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([1,2,3])\",Calculated(External),L1,FA1,9\n",
        ));
        let result = calculate_sn123(&mut table).unwrap();
        assert!(result.changed);
        let rows = lipid_rows(&table, "Triacylglycerol([1,2,3])");
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().any(|row| row[5] == EXPERIMENTAL && row[8] == "0.6"));
        assert!(rows.iter().any(|row| row[5] == CALCULATED_EXTERNAL && row[8] == "1.8"));
        assert!(!result.warnings.is_empty());
    }

    #[test]
    fn sn123_missing_positions_and_epsilon_are_zero() {
        let mut table = parse_rows(concat!(
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([1])\",Experimental,L1,FA1,0.9\n",
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([2])\",Experimental,L1,FA1,EPSILON\n",
        ));
        calculate_sn123(&mut table).unwrap();
        assert_eq!(
            lipid_rows(&table, "Triacylglycerol([1,2,3])")[0][8],
            "0.9"
        );
    }

    #[test]
    fn sn123_warns_and_prefers_experimental_when_source_methods_conflict() {
        let mut table = parse_rows(concat!(
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([1])\",Calculated(Internal),L1,FA1,0.4\n",
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([1])\",Experimental,L1,FA1,0.3\n",
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([2])\",Calculated(External),L1,FA1,0.8\n",
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([2])\",Calculated(Internal),L1,FA1,0.6\n",
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([3])\",Experimental,L1,FA1,0.9\n",
        ));
        let result = calculate_sn123(&mut table).unwrap();
        assert!(result.changed);
        assert_eq!(
            lipid_rows(&table, "Triacylglycerol([1,2,3])")[0][8],
            "1.8"
        );
        assert!(result.warnings.iter().any(|warning| warning.contains("Experimental")));
    }

    #[test]
    fn sn123_does_not_create_external_when_experimental_and_internal_already_exist() {
        let mut table = parse_rows(concat!(
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([1])\",Experimental,L1,FA1,0.3\n",
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([1,2,3])\",Calculated(Internal),L1,FA1,1.5\n",
            "\"(internal:(name:\"\"Test\"\",index:10))\",1,1997,Oil,\"Triacylglycerol([1,2,3])\",Experimental,L1,FA1,1.8\n",
        ));
        let original = table.clone();
        let result = calculate_sn123(&mut table).unwrap();
        assert!(!result.changed);
        assert_eq!(table, original);
        assert!(result.warnings.iter().any(|warning| warning.contains("Experimental")));
    }

    #[test]
    fn decimal_arithmetic_keeps_exact_difference_and_sum() {
        let total = Decimal::parse("2.453").unwrap();
        let sn2 = Decimal::parse("0.123").unwrap();
        assert_eq!(total.checked_sub(sn2).unwrap().render(), "2.33");
        let sn1 = Decimal::parse("0.3").unwrap();
        let sn3 = Decimal::parse("0.9").unwrap();
        assert_eq!(sn1.checked_add(sn2).unwrap().checked_add(sn3).unwrap().render(), "1.323");
    }
}

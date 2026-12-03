//! Запись колонки `Label` из колонки `FattyAcid` (`--labels`).
//!
//! ```text
//! index_cli --labels=omega               # заполнять пустые Label; None очищает Label
//! index_cli --labels=omega --overwrite   # заменять любые Label
//! index_cli --labels=common              # тривиальные названия (Oleic, ...)
//! ```
//!
//! `FattyAcid` — список кислот, поэтому и `Label` — ron-список строк: по одной метке на
//! каждую кислоту, в том же порядке, без пробелов: `["16:0"]`, `["16:0","18:0"]`,
//! `["18:2ω-6"]`, `["Oleic","Linoleic"]`. Одна кислота — список из одного элемента.
//!
//! Нотации: `omega` и `common`.
//!
//! ## `common`
//!
//! Тривиальное название кислоты из объединённой базы `data/*.en.ron` (`src/aocs.rs`): `["Palmitic"]`,
//! `["Oleic"]`, `["α-Linolenic"]`. Названия есть и у trans-, и у ацетиленовых кислот.
//! Невозможна — `Label` пустой — если хотя бы у одной кислоты списка нет названия в
//! объединённой базы RON. Остальные правила (пустой `FattyAcid`, режимы, неоднозначные метки) те же,
//! что у `omega`.
//!
//! ## `omega`
//!
//! Omega: `{длина цепи}:{число двойных связей}ω-{x}`, где `x` —
//! номер углерода от метильного конца, с которого начинается ближайшая к нему
//! двойная связь (`x = chain_length − position` последней связи):
//!
//! ```text
//! (16, [])          → 16:0         насыщенная: связей нет, пишется без `ω-x`
//! (18, [9])         → 18:1ω-9      олеиновая
//! (18, [9, 12])     → 18:2ω-6      линолевая
//! (18, [9, 12, 15]) → 18:3ω-3      α-линоленовая
//! ```
//!
//! Нотация невозможна — тогда вычисляемая метка пустая. В `omega` это происходит
//! для тройных связей и `Double(Trans)`, потому что omega-нотация не передаёт геометрию.
//!
//! Пустой `FattyAcid` означает отсутствие значения: прежний `Label` очищается.
//! Некорректный `FattyAcid` (ошибка RON, пустой список или связь вне цепи) отмечается
//! ошибкой, а соответствующая строка остаётся без изменений.
//!
//! Режимы:
//! * по умолчанию — вычисляемые метки записываются только в пустые `Label`;
//! * `--overwrite` — вычисляемая метка заменяет существующее значение, включая очистку,
//!   если выбранная нотация невозможна.
//!
//! Команда проверяет только входное поле `FattyAcid` и записывает `Label`. Остальные
//! правила CSV, в том числе диапазоны и суммы `Value` и согласованность меток между
//! строками, относятся к `--check`.
//!
//! Файлы меняются сразу: переписываются только изменённые таблицы, с сохранением
//! переводов строк и атомарной записью через временный файл.

use crate::{
    aocs,
    catalog::{self, FileEntry},
    columns,
    fatty_acid::{FattyAcid, Geometry, UnsaturatedBondKind},
    fix::{self, FixReport},
    problem::Problem,
    table::Table,
};
use clap::ValueEnum;
use std::{fs, path::Path};

/// Нотация, в которой пишутся метки.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Notation {
    /// `["18:2ω-6"]`
    Omega,
    /// `["Linoleic"]`: тривиальные названия из объединённой базы `data/*.en.ron`
    Common,
}

/// В какие ячейки писать.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Записывать метки кислот только в пустые `Label`; строки с `FattyAcid = None` очищать.
    FillEmpty,
    /// В любые: существующие метки заменяются.
    Overwrite,
}

impl Notation {
    /// Метка для списка кислот одной ячейки: ron-список строк по кислотам, `["a","b"]`.
    /// `None` — нотация невозможна. Список не должен быть пустым.
    fn label(self, list: &[FattyAcid]) -> Option<String> {
        match self {
            Self::Omega => omega_of_list(list),
            Self::Common => common_of_list(list),
        }
    }
}

/// Omega-нотация одной кислоты. `None` — невозможна (см. описание модуля).
fn omega(fatty_acid: &FattyAcid) -> Option<String> {
    let bonds = &fatty_acid.unsaturated_bonds;
    let Some(last) = bonds.iter().map(|bond| bond.position).max() else {
        // насыщенная: `ω-x` не определено, пишется только `{длина}:0`
        return Some(format!("{}:0", fatty_acid.chain_length));
    };
    let double_cis_or_unspecified = bonds.iter().all(|bond| {
        matches!(
            bond.kind,
            UnsaturatedBondKind::Double(None | Some(Geometry::Cis))
        )
    });
    if !double_cis_or_unspecified {
        return None;
    }
    // связь стоит между атомами цепи: `last` < `chain_length`, иначе `ω-0`
    let from_methyl_end = fatty_acid
        .chain_length
        .checked_sub(last)
        .filter(|&distance| distance > 0)?;
    Some(format!(
        "{}:{}ω-{from_methyl_end}",
        fatty_acid.chain_length,
        bonds.len()
    ))
}

/// Omega-метки всех кислот списка (`["16:0","18:0"]`).
fn omega_of_list(list: &[FattyAcid]) -> Option<String> {
    list_label(list, omega)
}

/// Тривиальные названия всех кислот списка (`["Palmitic","Stearic"]`).
fn common_of_list(list: &[FattyAcid]) -> Option<String> {
    list_label(list, |fatty_acid| {
        aocs::common_name(fatty_acid).map(str::to_owned)
    })
}

/// Метки всех кислот списка как ron-список строк. Если метки нет хотя бы у одной
/// кислоты — `None`: пропуск в списке сбил бы соответствие меток кислотам по позициям.
fn list_label(
    list: &[FattyAcid],
    label_of: impl Fn(&FattyAcid) -> Option<String>,
) -> Option<String> {
    let labels = list.iter().map(label_of).collect::<Option<Vec<_>>>()?;
    let quoted: Vec<String> = labels.iter().map(|label| ron_string(label)).collect();
    Some(format!("[{}]", quoted.join(",")))
}

/// Строка в кавычках по правилам ron.
fn ron_string(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}

/// Что сделано с файлом.
#[derive(Debug, Default, PartialEq, Eq)]
struct Summary {
    /// Было пусто, стала метка
    filled: usize,
    /// Была одна метка, стала другая
    replaced: usize,
    /// Была метка, стала пустой (нотация невозможна)
    cleared: usize,
}

impl Summary {
    fn changes(&self) -> usize {
        self.filled + self.replaced + self.cleared
    }

    fn describe(&self, notation: Notation) -> String {
        let name = format!("{notation:?}").to_lowercase();
        let parts: Vec<String> = [
            (self.filled, "filled"),
            (self.replaced, "replaced"),
            (self.cleared, "cleared"),
        ]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, what)| format!("{count} {what}"))
        .collect();
        format!("`Label` cells in {name} notation: {}", parts.join(", "))
    }
}

pub fn apply(root: &Path, notation: Notation, mode: Mode) -> FixReport {
    let mut report = FixReport::default();
    for directory in catalog::scan(root, &mut report.problems) {
        for file in &directory.csv_files {
            write_file(file, notation, mode, &mut report);
        }
    }
    report
}

fn write_file(file: &FileEntry, notation: Notation, mode: Mode, report: &mut FixReport) {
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

    let (summary, row_errors) = match rewrite(&mut table, notation, mode) {
        Ok(result) => result,
        Err(message) => {
            report.problems.push(Problem::error(&file.relative, message));
            return;
        }
    };
    for message in row_errors {
        report
            .problems
            .push(Problem::error(&file.relative, message));
    }
    if summary.changes() == 0 {
        return;
    }
    match fix::write_table(&file.path, &table) {
        Ok(()) => report
            .changed
            .push(format!("{}: {}", file.relative, summary.describe(notation))),
        Err(message) => report
            .problems
            .push(Problem::error(&file.relative, message)),
    }
}

/// Содержимое `FattyAcid`: пустая ячейка допустима, а непустое значение
/// должно быть корректным непустым списком кислот.
fn parse_cell(text: &str) -> Result<Option<Vec<FattyAcid>>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let list = FattyAcid::parse_list(text)?;
    if list.is_empty() {
        return Err("must be a non-empty RON list".to_owned());
    }
    for (index, fatty_acid) in list.iter().enumerate() {
        if let Some(problem) = fatty_acid.problem() {
            return Err(format!("item {} {problem}", index + 1));
        }
    }
    Ok(Some(list))
}

/// Переписывает только `Label`, используя `FattyAcid` как входные данные.
/// Остальные колонки и правила файла здесь не проверяются.
fn rewrite(
    table: &mut Table,
    notation: Notation,
    mode: Mode,
) -> Result<(Summary, Vec<String>), String> {
    let unique_position = |name: &str| -> Result<usize, String> {
        let positions: Vec<usize> = table
            .header
            .iter()
            .enumerate()
            .filter_map(|(index, column)| (column == name).then_some(index))
            .collect();
        match positions.as_slice() {
            [position] => Ok(*position),
            [] => Err(format!("missing required column `{name}`")),
            _ => Err(format!("column `{name}` occurs more than once")),
        }
    };
    let label_position = unique_position(columns::LABEL)?;
    let fatty_acid_position = unique_position(columns::FATTY_ACID)?;

    let mut summary = Summary::default();
    let mut row_errors = Vec::new();
    for (row_index, row) in table.rows.iter_mut().enumerate() {
        let parsed = match parse_cell(&row[fatty_acid_position]) {
            Ok(parsed) => parsed,
            Err(error) => {
                row_errors.push(format!(
                    "row {}: invalid `{}`: {error}",
                    row_index + 2,
                    columns::FATTY_ACID
                ));
                continue;
            }
        };

        // Отсутствие FattyAcid всегда означает пустой Label. Иначе при обычном
        // режиме заполняем только пустые Label, а --overwrite заменяет их.
        let computed = parsed
            .as_deref()
            .map(|list| notation.label(list).unwrap_or_default())
            .unwrap_or_default();
        let current = &row[label_position];
        let target = match (parsed, mode) {
            (None, _) => Some(String::new()),
            (Some(_), Mode::FillEmpty) => {
                (current.trim().is_empty() && !computed.is_empty()).then_some(computed)
            }
            (Some(_), Mode::Overwrite) => Some(computed),
        };
        let Some(new_value) = target else { continue };
        let cell = &mut row[label_position];
        if *cell == new_value {
            continue;
        }
        match (cell.trim().is_empty(), new_value.is_empty()) {
            (true, false) => summary.filled += 1,
            (false, false) => summary.replaced += 1,
            (false, true) => summary.cleared += 1,
            (true, true) => {}
        }
        *cell = new_value;
    }
    Ok((summary, row_errors))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fatty_acid::UnsaturatedBond, table::LineEnding};

    fn bond(position: u8, kind: UnsaturatedBondKind) -> UnsaturatedBond {
        UnsaturatedBond { position, kind }
    }

    fn cis(position: u8) -> UnsaturatedBond {
        bond(position, UnsaturatedBondKind::Double(Some(Geometry::Cis)))
    }

    fn trans(position: u8) -> UnsaturatedBond {
        bond(position, UnsaturatedBondKind::Double(Some(Geometry::Trans)))
    }

    fn acid(chain_length: u8, bonds: Vec<UnsaturatedBond>) -> FattyAcid {
        FattyAcid {
            chain_length,
            unsaturated_bonds: bonds,
        }
    }

    fn ron(fatty_acid: &FattyAcid) -> String {
        crate::fatty_acid::ron_options()
            .to_string(&[fatty_acid])
            .unwrap()
    }

    fn table(rows: &[(&str, &str)]) -> Table {
        Table {
            header: vec![columns::LABEL.to_owned(), columns::FATTY_ACID.to_owned()],
            rows: rows
                .iter()
                .map(|(label, fatty_acid)| vec![(*label).to_owned(), (*fatty_acid).to_owned()])
                .collect(),
            line_ending: LineEnding::Lf,
            has_byte_order_mark: false,
        }
    }

    fn labels(table: &Table) -> Vec<&str> {
        table.rows.iter().map(|row| row[0].as_str()).collect()
    }

    #[test]
    fn omega_counts_from_the_methyl_end() {
        assert_eq!(omega(&acid(18, vec![cis(9)])).as_deref(), Some("18:1ω-9"));
        assert_eq!(
            omega(&acid(18, vec![cis(9), cis(12)])).as_deref(),
            Some("18:2ω-6")
        );
        assert_eq!(
            omega(&acid(18, vec![cis(9), cis(12), cis(15)])).as_deref(),
            Some("18:3ω-3")
        );
        assert_eq!(
            omega(&acid(20, vec![cis(5), cis(8), cis(11), cis(14), cis(17)])).as_deref(),
            Some("20:5ω-3")
        );
        // порядок связей в списке не важен
        assert_eq!(
            omega(&acid(18, vec![cis(12), cis(9)])).as_deref(),
            Some("18:2ω-6")
        );
    }

    #[test]
    fn bond_at_n_minus_one_is_omega_one() {
        let unspecified = bond(17, UnsaturatedBondKind::Double(None));
        assert_eq!(omega(&acid(18, vec![unspecified])).as_deref(), Some("18:1ω-1"));
    }

    #[test]
    fn saturated_is_written_without_omega_x() {
        assert_eq!(omega(&acid(16, vec![])).as_deref(), Some("16:0"));
        assert_eq!(omega(&acid(4, vec![])).as_deref(), Some("4:0"));
        assert_eq!(
            omega_of_list(&[acid(16, vec![])]).as_deref(),
            Some(r#"["16:0"]"#)
        );
        assert_eq!(
            omega_of_list(&[acid(16, vec![]), acid(18, vec![])]).as_deref(),
            Some(r#"["16:0","18:0"]"#)
        );
    }

    #[test]
    fn omega_is_impossible_for_trans_triple_and_bonds_outside_the_chain() {
        assert_eq!(omega(&acid(18, vec![trans(9)])), None);
        // одна trans-связь среди cis портит всю нотацию
        assert_eq!(omega(&acid(18, vec![cis(9), trans(12)])), None);
        let triple = bond(9, UnsaturatedBondKind::Triple);
        assert_eq!(omega(&acid(18, vec![triple])), None);
        // связь вне цепи
        assert_eq!(omega(&acid(18, vec![cis(18)])), None);
    }

    #[test]
    fn ron_strings_are_escaped() {
        assert_eq!(ron_string("Mikusch's"), "\"Mikusch's\"");
        assert_eq!(ron_string("cis,cis-Stillingic"), "\"cis,cis-Stillingic\"");
        assert_eq!(ron_string(r#"a"b\c"#), r#""a\"b\\c""#);
    }

    #[test]
    fn common_names_cover_what_omega_cannot() {
        let oleic = ron(&acid(18, vec![cis(9)]));
        let palmitic = ron(&acid(16, vec![]));
        let elaidic = ron(&acid(18, vec![trans(9)]));
        let unknown = ron(&acid(18, vec![cis(2)]));
        let mixture = format!("[{},{}]", &oleic[1..oleic.len() - 1], &palmitic[1..palmitic.len() - 1]);
        let mut table = table(&[
            ("", &oleic),
            ("", &palmitic),
            ("", &elaidic),
            ("", &unknown),
            ("", &mixture),
        ]);
        let (summary, errors) = rewrite(&mut table, Notation::Common, Mode::FillEmpty).unwrap();
        assert!(errors.is_empty());
        // trans-кислота имеет название, хотя omega для неё невозможна; неизвестной — пусто
        assert_eq!(
            labels(&table),
            [
                r#"["Oleic"]"#,
                r#"["Palmitic"]"#,
                r#"["Elaidic"]"#,
                "",
                r#"["Oleic","Palmitic"]"#
            ]
        );
        assert_eq!(summary.filled, 4);
    }

    #[test]
    fn common_rewrites_linoleic_from_the_exact_alpha_key() {
        let linoleic = ron(&acid(18, vec![cis(9), cis(12)]));
        let mut table = table(&[("", &linoleic)]);

        let (summary, errors) = rewrite(&mut table, Notation::Common, Mode::Overwrite).unwrap();
        assert!(errors.is_empty());

        assert_eq!(labels(&table), [r#"["Linoleic"]"#]);
        assert_eq!(summary.filled, 1);
    }

    #[test]
    fn mixture_gives_one_label_per_acid_in_order() {
        let n9 = acid(18, vec![cis(9)]);
        let n6 = acid(18, vec![cis(9), cis(12)]);
        let saturated = acid(18, vec![]);
        assert_eq!(
            omega_of_list(&[n9.clone(), n6.clone()]).as_deref(),
            Some(r#"["18:1ω-9","18:2ω-6"]"#)
        );
        // одинаковые метки у разных кислот не склеиваются: список по позициям
        assert_eq!(
            omega_of_list(&[n9.clone(), n9.clone()]).as_deref(),
            Some(r#"["18:1ω-9","18:1ω-9"]"#)
        );
        assert_eq!(
            omega_of_list(&[n9.clone(), saturated]).as_deref(),
            Some(r#"["18:1ω-9","18:0"]"#)
        );
        // одна невозможная кислота — вся метка пустая (иначе съедут позиции)
        assert_eq!(omega_of_list(&[n9, acid(18, vec![trans(9)])]), None);
    }

    #[test]
    fn fatty_acid_cells_are_parsed_and_validated() {
        assert_eq!(parse_cell(""), Ok(None));
        assert_eq!(parse_cell("  "), Ok(None));
        assert!(parse_cell("[]").unwrap_err().contains("non-empty"));
        assert!(parse_cell("broken").is_err());
        // связь вне цепи
        assert!(parse_cell(
            "[(chain_length:18,unsaturated_bonds:[(position:18,kind:Triple)])]"
        )
        .unwrap_err()
        .contains("outside 1..17"));
        assert_eq!(
            parse_cell(&format!(" {} ", ron(&acid(18, vec![cis(9)])))),
            Ok(Some(vec![acid(18, vec![cis(9)])]))
        );
    }

    #[test]
    fn fill_mode_writes_only_into_empty_labels() {
        let oleic = ron(&acid(18, vec![cis(9)]));
        let linoleic = ron(&acid(18, vec![cis(9), cis(12)]));
        let palmitic = ron(&acid(16, vec![]));
        let mut table = table(&[
            ("", &oleic),
            ("C18:2", &linoleic),
            ("", &palmitic),
            ("  ", &linoleic),
        ]);
        let (summary, errors) = rewrite(&mut table, Notation::Omega, Mode::FillEmpty).unwrap();
        assert!(errors.is_empty());
        // существующая метка осталась; пробелы считаются пустой меткой
        assert_eq!(labels(&table), [r#"["18:1ω-9"]"#, "C18:2", r#"["16:0"]"#, r#"["18:2ω-6"]"#]);
        assert_eq!(summary.filled, 3);
        assert_eq!((summary.replaced, summary.cleared), (0, 0));
    }

    #[test]
    fn overwrite_mode_replaces_and_clears() {
        let oleic = ron(&acid(18, vec![cis(9)]));
        let palmitic = ron(&acid(16, vec![]));
        let elaidic = ron(&acid(18, vec![trans(9)]));
        let mut table = table(&[
            ("C18:1", &oleic),
            ("C16:0", &palmitic),
            (r#"["18:1ω-9"]"#, &oleic),
            ("18:1t", &elaidic),
        ]);
        let (summary, errors) = rewrite(&mut table, Notation::Omega, Mode::Overwrite).unwrap();
        assert!(errors.is_empty());
        // trans — нотация невозможна, метка стирается
        assert_eq!(labels(&table),
            [r#"["18:1ω-9"]"#, r#"["16:0"]"#, r#"["18:1ω-9"]"#, ""]);
        assert_eq!(
            (summary.filled, summary.replaced, summary.cleared),
            (0, 2, 1)
        );
    }

    #[test]
    fn empty_fatty_acid_always_gets_an_empty_label() {
        // Даже в режиме заполнения пустых ячеек старая метка недопустима у None.
        let mut fill = table(&[("Unidentified", ""), ("", "  ")]);
        let (summary, errors) = rewrite(&mut fill, Notation::Omega, Mode::FillEmpty).unwrap();
        assert!(errors.is_empty());
        assert_eq!(labels(&fill), ["", ""]);
        assert_eq!(summary.cleared, 1);

        let mut overwrite = table(&[("Unidentified", ""), ("", "  ")]);
        let (summary, errors) = rewrite(&mut overwrite, Notation::Omega, Mode::Overwrite).unwrap();
        assert!(errors.is_empty());
        assert_eq!(labels(&overwrite), ["", ""]);
        assert_eq!(summary.cleared, 1);
    }

    #[test]
    fn invalid_fatty_acid_is_reported_and_its_label_is_untouched() {
        let mut table = table(&[("X", "broken"), ("Y", "[]")]);
        let (summary, errors) = rewrite(&mut table, Notation::Omega, Mode::Overwrite).unwrap();
        assert_eq!(summary, Summary::default());
        assert_eq!(labels(&table), ["X", "Y"]);
        assert_eq!(errors.len(), 2);
        assert!(errors[0].contains("row 2"));
        assert!(errors[0].contains("FattyAcid"));
    }

    #[test]
    fn duplicate_labels_are_written_and_left_for_full_check() {
        // Запись Label не должна выполнять правила проверки уникальности меток.
        let linoleic = ron(&acid(18, vec![cis(9), cis(12)]));
        let other = ron(&acid(18, vec![cis(8), cis(12)]));
        let mut table = table(&[("", &linoleic), ("", &other)]);
        let (summary, errors) = rewrite(&mut table, Notation::Omega, Mode::FillEmpty).unwrap();
        assert!(errors.is_empty());
        assert_eq!(labels(&table), [r#"["18:2ω-6"]"#, r#"["18:2ω-6"]"#]);
        assert_eq!(summary.filled, 2);
    }

    #[test]
    fn missing_required_label_columns_are_reported() {
        let mut table = Table {
            header: vec!["A".to_owned()],
            rows: vec![vec!["x".to_owned()]],
            line_ending: LineEnding::Lf,
            has_byte_order_mark: false,
        };
        assert!(rewrite(&mut table, Notation::Omega, Mode::Overwrite)
            .unwrap_err()
            .contains("missing required column"));
    }

}

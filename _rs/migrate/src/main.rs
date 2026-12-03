//! Проверка и исправление csv-каталога (`ThirdParty/<Автор><Год>/*.csv`).
//!
//! ```text
//! index_cli --check                       # полная проверка всех правил
//! index_cli --fix                         # автоматические исправления, затем полная проверка
//! index_cli --readme                      # создать или обновить README.md
//! index_cli --sort-columns                # переставить колонки в стандартный порядок
//! index_cli --migrate-legacy-format       # ВРЕМЕННО: преобразовать старый CSV-формат
//! index_cli --migrate-doi                 # ВРЕМЕННО: объединить старую колонку DOI с полем ID.doi
//! index_cli --migrate-triacylglycerol-values # ВРЕМЕННО: умножить Value на число позиций
//! index_cli --calculate-sn123           # рассчитать/обновить Calculated(External) для [1,2,3]
//! index_cli --calculate-sn13            # рассчитать/обновить Calculated(External) для [1,3]
//! index_cli --labels=common         # Label из FattyAcid по тривиальным названиям
//! index_cli --labels=omega          # Label в omega-нотации
//! index_cli --labels=omega --overwrite
//! index_cli --tolerance 0.01              # базовый допуск на одну позицию (по умолчанию 0.1)
//! ```
//!
//! Команды записи выполняют только свою задачу. `--check` запускает все правила,
//! `--fix` сначала применяет однозначные автоматические исправления, затем проверяет.
//! Без команды запускается `--check`.

use clap::Parser;
use label::{Mode, Notation};
use problem::Severity;
use std::{path::PathBuf, process::ExitCode};

mod aocs;
mod catalog;
mod calculate;
mod check;
mod columns;
mod directory;
mod file_name;
mod fatty_acid;
mod fix;
mod index;
mod id;
mod label;
mod lipid;
mod migrate_legacy_format;
mod migrate_doi;
mod migrate_triacylglycerol_values;
mod method;
mod problem;
mod ron_identifier;
mod readme;
mod sort;
mod table;
mod text;
mod verify;

#[derive(Parser)]
#[command(version, about)]
struct Arguments {
    /// Корень каталога: csv ищутся рекурсивно (скрытые папки пропускаются)
    #[arg(long, default_value = ".")]
    root: PathBuf,
    /// Полная проверка всех правил
    #[arg(long)]
    check: bool,
    /// Применить все однозначные автоматические исправления, затем выполнить полную проверку
    #[arg(long)]
    fix: bool,
    /// Создать или обновить README.md в папках с CSV и сводный README в корне
    #[arg(long)]
    readme: bool,
    /// Базовый абсолютный допуск суммы Value на одну позицию; для Triacylglycerol
    /// фактический допуск умножается на число стереоспецифических позиций
    #[arg(long, default_value_t = 0.1)]
    tolerance: f64,
    /// ВРЕМЕННО: преобразовать CSV из старой схемы (Date, Lipids, RON FattyAcid и проценты)
    #[arg(long, conflicts_with_all = [
        "check", "fix", "readme", "migrate_triacylglycerol_values",
        "calculate_sn123", "calculate_sn13", "labels", "overwrite", "sort_columns", "migrate_doi"
    ])]
    migrate_legacy_format: bool,
    /// ВРЕМЕННО: перенести старую колонку DOI в поле doi структуры ID
    #[arg(long, conflicts_with_all = [
        "check", "fix", "readme", "migrate_legacy_format", "migrate_triacylglycerol_values",
        "calculate_sn123", "calculate_sn13", "labels", "overwrite", "sort_columns"
    ])]
    migrate_doi: bool,
    /// ВРЕМЕННАЯ миграция: умножить Value у Triacylglycerol на число позиций в RON-списке
    #[arg(long)]
    migrate_triacylglycerol_values: bool,
    /// Рассчитать/обновить Calculated(External) для Triacylglycerol([1,2,3]) как сумму [1], [2], [3]
    #[arg(long, conflicts_with = "calculate_sn13")]
    calculate_sn123: bool,
    /// Рассчитать/обновить Calculated(External) для Triacylglycerol([1,3]) как [1,2,3] минус [2]
    #[arg(long, conflicts_with = "calculate_sn123")]
    calculate_sn13: bool,
    /// Записать колонку `Label` из `FattyAcid` в указанной нотации. Проверяется только `FattyAcid`;
    /// пустой `FattyAcid` очищает `Label`, неразбираемый `FattyAcid` оставляет строку без изменений.
    #[arg(long, value_enum, value_name = "NOTATION")]
    labels: Option<Notation>,
    /// Вместе с `--labels`: заменять и непустые `Label`
    #[arg(long, requires = "labels")]
    overwrite: bool,
    /// Переставить колонки CSV в стандартный порядок; необязательные колонки остаются необязательными
    #[arg(long)]
    sort_columns: bool,
}

fn main() -> ExitCode {
    execute(Arguments::parse())
}

fn execute(arguments: Arguments) -> ExitCode {
    if !arguments.root.is_dir() {
        eprintln!("error: {} is not a directory", arguments.root.display());
        return ExitCode::FAILURE;
    }
    if !arguments.tolerance.is_finite() || arguments.tolerance < 0.0 {
        eprintln!("error: --tolerance must be a non-negative number");
        return ExitCode::FAILURE;
    }

    let github_actions = std::env::var_os("GITHUB_ACTIONS").is_some();
    let mut problems = Vec::new();
    let mut changed = Vec::new();

    // --fix применяет автоматические исправления до проверки. Порядок важен:
    // сначала нормализуем содержимое и имена, затем канонический порядок колонок.
    if arguments.fix {
        let report = fix::apply(&arguments.root);
        changed.extend(report.changed.into_iter().map(|line| format!("fixed: {line}")));
        problems.extend(report.problems);

        let report = sort::apply_columns(&arguments.root);
        changed.extend(
            report
                .changed
                .into_iter()
                .map(|line| format!("sorted columns: {line}")),
        );
        problems.extend(report.problems);
    } else if arguments.sort_columns {
        let report = sort::apply_columns(&arguments.root);
        changed.extend(
            report
                .changed
                .into_iter()
                .map(|line| format!("sorted columns: {line}")),
        );
        problems.extend(report.problems);
    }

    // Конвертация legacy-схемы самостоятельна: её результат проверяется отдельным --check.
    if arguments.migrate_legacy_format {
        let report = migrate_legacy_format::apply(&arguments.root);
        changed.extend(
            report
                .changed
                .into_iter()
                .map(|line| format!("migrated legacy CSV: {line}")),
        );
        problems.extend(report.problems);
    }

    // Временная миграция старого DOI выполняется отдельно: DOI добавляется
    // в поле `doi` структуры ID, а существующие внутренние ID сохраняются.
    if arguments.migrate_doi {
        let report = migrate_doi::apply(&arguments.root);
        changed.extend(
            report
                .changed
                .into_iter()
                .map(|line| format!("migrated DOI to ID: {line}")),
        );
        problems.extend(report.problems);
    }

    // Временная миграция шкалы Value выполняется отдельно от полной проверки.
    // Она меняет только числовые Value в строках Triacylglycerol с двумя или
    // тремя позициями; EPSILON, пустые значения и остальные липиды не затрагивает.
    if arguments.migrate_triacylglycerol_values {
        let report = migrate_triacylglycerol_values::apply(&arguments.root);
        changed.extend(
            report
                .changed
                .into_iter()
                .map(|line| format!("migrated triacylglycerol values: {line}")),
        );
        problems.extend(report.problems);
    }

    // Расчёты — самостоятельные команды. Перезаписываются только строки
    // Calculated(External); Experimental и Calculated(Internal) защищены.
    if arguments.calculate_sn123 {
        let report = calculate::apply_sn123(&arguments.root);
        changed.extend(
            report
                .changed
                .into_iter()
                .map(|line| format!("calculated sn-1,2,3: {line}")),
        );
        problems.extend(report.problems);
    }
    if arguments.calculate_sn13 {
        let report = calculate::apply_sn13(&arguments.root);
        changed.extend(
            report
                .changed
                .into_iter()
                .map(|line| format!("calculated sn-1,3: {line}")),
        );
        problems.extend(report.problems);
    }

    // Генерация Label — самостоятельная операция: она читает и проверяет только
    // FattyAcid, записывает Label и не запускает общую проверку Value/каталога.
    if let Some(notation) = arguments.labels {
        let mode = if arguments.overwrite {
            Mode::Overwrite
        } else {
            Mode::FillEmpty
        };
        let report = label::apply(&arguments.root, notation, mode);
        changed.extend(report.changed.into_iter().map(|line| format!("labels: {line}")));
        problems.extend(report.problems);
    }

    // README строится отдельно и не запускает полную проверку каталога.
    if arguments.readme {
        let report = readme::apply(&arguments.root);
        changed.extend(report.changed.into_iter().map(|line| format!("readme: {line}")));
        problems.extend(report.problems);
    }

    // Без явной команды сохраняем привычное поведение: полный check.
    // Любой самостоятельный режим записи не запускает проверку не относящихся к нему правил.
    let has_action = arguments.fix
        || arguments.readme
        || arguments.labels.is_some()
        || arguments.sort_columns
        || arguments.migrate_legacy_format
        || arguments.migrate_doi
        || arguments.migrate_triacylglycerol_values
        || arguments.calculate_sn123
        || arguments.calculate_sn13;
    let should_check = arguments.check || arguments.fix || !has_action;
    let mut checked_summary = None;
    if should_check {
        let outcome = verify::run(&arguments.root, arguments.tolerance);
        problems.extend(outcome.problems);
        checked_summary = Some((outcome.directories.len(), outcome.file_count));
    }

    for line in changed {
        println!("{line}");
    }
    for problem in &problems {
        eprintln!("{}", problem.render(github_actions));
    }
    let errors = problems
        .iter()
        .filter(|problem| problem.severity == Severity::Error)
        .count();
    let warnings = problems.len() - errors;

    if let Some((directory_count, file_count)) = checked_summary {
        println!(
            "{directory_count} directories, {file_count} files: {errors} errors, {warnings} warnings"
        );
    } else if errors > 0 || warnings > 0 {
        println!("{errors} errors, {warnings} warnings");
    }

    if errors > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

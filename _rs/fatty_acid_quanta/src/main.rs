//! Добавляет в CSV колонку с квантами (свёртка профилей жирных кислот).
//! Описание алгоритма: fatty_acid_convolution_spec.md.

mod axis;
mod fatty_acid;
mod profile;
mod quantization;

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use clap::{Parser, ValueEnum};

use crate::axis::{Axis, AxisConfiguration, ChainLengthBoundaries, WindowScheme};
use crate::fatty_acid::parse_fatty_acids;
use crate::profile::{convolve_profile, ConvolutionConfiguration, ProfileEntry};

/// Вид значения в новой колонке.
#[derive(Debug, Clone, Copy, ValueEnum)]
#[value(rename_all = "snake_case")]
enum ColumnFormat {
    /// RON: `(quanta_count:4,groups:[(group:UnsaturationClass(Saturated),quanta:1),...])`
    Ron,
    /// Кратко: `SFA:1/4 MUFA:2/4 PUFA:1/4`
    Compact,
}

#[derive(Debug, Parser)]
#[command(
    version,
    about = "Добавляет в CSV колонку с квантами: свёртка профилей жирных кислот",
    long_about = "Профиль — строки CSV с одинаковыми значениями всех колонок, кроме колонок \
жирной кислоты, значения и игнорируемых (по умолчанию Label). Кванты считаются отдельно для каждого \
профиля, а их состояние целиком (группы с ненулевым числом квантов) пишется в новую колонку RON \
одинаково для всех строк профиля."
)]
struct Arguments {
    /// Входной CSV, либо директория (все подходящие файлы внутри обрабатываются
    /// рекурсивно); `-` — стандартный ввод
    input: PathBuf,

    /// Выходной CSV (по умолчанию стандартный вывод). Если на входе директория,
    /// это выходная директория: в ней повторяется структура входной
    #[arg(short, long, conflicts_with = "overwrite")]
    output: Option<PathBuf>,

    /// Перезаписать входной файл результатом (для директории — каждый файл
    /// внутри). Запись атомарная: при ошибке исходный файл не меняется
    #[arg(long)]
    overwrite: bool,

    /// Расширение файлов при обходе директории, без точки (`*` — любые файлы)
    #[arg(long, default_value = "csv")]
    file_extension: String,

    /// Ось свёртки
    #[arg(long, value_enum)]
    axis: Axis,

    /// Схема окон объединения
    #[arg(long, value_enum, default_value_t = WindowScheme::Identity)]
    window_scheme: WindowScheme,

    /// Число квантов N (сумма квантов профиля всегда равна N)
    #[arg(long, default_value_t = 4, value_parser = clap::value_parser!(u32).range(1..))]
    quanta_count: u32,

    /// Вид значения в новой колонке
    #[arg(long, value_enum, default_value_t = ColumnFormat::Ron)]
    column_format: ColumnFormat,

    /// Имя новой колонки
    #[arg(long, default_value = "Quanta")]
    column_name: String,

    /// Колонка с жирной кислотой (RON)
    #[arg(long, default_value = "FattyAcid")]
    fatty_acid_column: String,

    /// Колонка со значением (доля, количество)
    #[arg(long, default_value = "Value")]
    value_column: String,

    /// Значение, которым заменяется текст `EPSILON` в колонке значений
    /// (очень малое количество). По умолчанию `f64::EPSILON`
    #[arg(long, default_value_t = f64::EPSILON)]
    epsilon: f64,

    /// Колонки, определяющие профиль. По умолчанию все, кроме колонок
    /// кислоты, значения и игнорируемых
    #[arg(long, value_delimiter = ',')]
    profile_columns: Option<Vec<String>>,

    /// Колонки, которые не входят в ключ профиля, если он не задан явно
    #[arg(long, value_delimiter = ',', default_value = "Label")]
    ignore_columns: Vec<String>,

    /// Верхние границы классов по длине цепи для SCFA, MCFA, LCFA (включительно)
    #[arg(long, default_value = "5,12,21")]
    chain_length_class_maximums: ChainLengthBoundaries,

    /// Оси позиций: минимальная доля ненасыщенных кислот, %; ниже — состояния нет
    #[arg(long, default_value_t = 10.0)]
    minimum_unsaturated_share: f64,
}

fn main() -> Result<()> {
    let arguments = Arguments::parse();
    run(&arguments)
}

fn run(arguments: &Arguments) -> Result<()> {
    let axis_configuration = AxisConfiguration {
        axis: arguments.axis,
        window_scheme: arguments.window_scheme,
        chain_length_boundaries: arguments.chain_length_class_maximums,
    };
    axis_configuration.validate()?;
    if !arguments.epsilon.is_finite() || arguments.epsilon < 0.0 {
        bail!("--epsilon должно быть неотрицательным числом");
    }
    let configuration = ConvolutionConfiguration {
        axis_configuration,
        quanta_count: arguments.quanta_count,
        minimum_unsaturated_share: arguments.minimum_unsaturated_share,
    };

    if arguments.input.to_str() == Some("-") {
        if arguments.overwrite {
            bail!("--overwrite нельзя использовать со стандартным вводом");
        }
        let bytes = convolve_csv(io::stdin(), arguments, &configuration)?;
        return write_output(&bytes, arguments.output.as_deref());
    }

    if arguments.input.is_dir() {
        run_directory(arguments, &configuration)
    } else {
        process_file(
            &arguments.input,
            arguments.output.as_deref(),
            arguments,
            &configuration,
        )
    }
}

/// Обрабатывает каждый подходящий файл внутри директории, включая вложенные.
/// Ошибка в одном файле не останавливает остальные: они выводятся в конце
fn run_directory(arguments: &Arguments, configuration: &ConvolutionConfiguration) -> Result<()> {
    if !arguments.overwrite && arguments.output.is_none() {
        bail!(
            "для директории задайте выходную директорию через --output или перезапись через --overwrite"
        );
    }

    let mut all_files = Vec::new();
    collect_files(&arguments.input, &mut all_files)?;
    let files: Vec<PathBuf> = all_files
        .into_iter()
        .filter(|path| matches_extension(path, &arguments.file_extension))
        .collect();
    if files.is_empty() {
        bail!(
            "в {} нет файлов с расширением {} (см. --file-extension)",
            arguments.input.display(),
            arguments.file_extension
        );
    }

    let mut failure_count = 0usize;
    for path in &files {
        let output_path = match &arguments.output {
            Some(output_directory) => {
                let relative_path = path
                    .strip_prefix(&arguments.input)
                    .with_context(|| format!("не удалось получить относительный путь {}", path.display()))?;
                Some(output_directory.join(relative_path))
            }
            None => None,
        };
        if let Err(error) = process_file(path, output_path.as_deref(), arguments, configuration) {
            failure_count += 1;
            eprintln!("{}: {error:#}", path.display());
        }
    }
    if failure_count > 0 {
        bail!(
            "не удалось обработать файлов: {failure_count} из {}",
            files.len()
        );
    }
    eprintln!("обработано файлов: {}", files.len());
    Ok(())
}

/// Рекурсивно собирает файлы директории в порядке имён.
/// Символические ссылки пропускаются, чтобы не зациклиться на обходе
fn collect_files(directory: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    let mut entries = fs::read_dir(directory)
        .with_context(|| format!("не удалось прочитать директорию {}", directory.display()))?
        .collect::<std::result::Result<Vec<fs::DirEntry>, io::Error>>()
        .with_context(|| format!("не удалось прочитать директорию {}", directory.display()))?;
    entries.sort_by_key(|entry| entry.path());
    for entry in entries {
        let path = entry.path();
        let file_type = entry
            .file_type()
            .with_context(|| format!("не удалось определить тип {}", path.display()))?;
        if file_type.is_dir() {
            collect_files(&path, files)?;
        } else if file_type.is_file() {
            files.push(path);
        }
    }
    Ok(())
}

fn matches_extension(path: &Path, extension: &str) -> bool {
    let extension = extension.trim_start_matches('.');
    if extension == "*" {
        return true;
    }
    path.extension()
        .and_then(|actual| actual.to_str())
        .map_or(false, |actual| actual.eq_ignore_ascii_case(extension))
}

/// Обрабатывает один файл. Результат уходит во входной файл (`--overwrite`),
/// в `output_path` или, если его нет, в стандартный вывод
fn process_file(
    input_path: &Path,
    output_path: Option<&Path>,
    arguments: &Arguments,
    configuration: &ConvolutionConfiguration,
) -> Result<()> {
    let file = File::open(input_path)
        .with_context(|| format!("не удалось открыть {}", input_path.display()))?;
    let bytes = convolve_csv(file, arguments, configuration)?;
    if arguments.overwrite {
        replace_file(input_path, &bytes)
    } else {
        write_output(&bytes, output_path)
    }
}

fn write_output(bytes: &[u8], output_path: Option<&Path>) -> Result<()> {
    match output_path {
        Some(path) => {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)
                    .with_context(|| format!("не удалось создать директорию {}", parent.display()))?;
            }
            fs::write(path, bytes)
                .with_context(|| format!("не удалось записать {}", path.display()))
        }
        None => {
            let mut standard_output = io::stdout().lock();
            standard_output.write_all(bytes)?;
            standard_output.flush()?;
            Ok(())
        }
    }
}

/// Заменяет файл через временный файл рядом с ним: при ошибке на любом шаге
/// исходный файл остаётся нетронутым. Права доступа сохраняются
fn replace_file(path: &Path, bytes: &[u8]) -> Result<()> {
    // Если путь — символическая ссылка, заменяется файл, на который она указывает
    let path = fs::canonicalize(path)
        .with_context(|| format!("не удалось определить путь {}", path.display()))?;
    let file_name = path
        .file_name()
        .with_context(|| format!("у пути {} нет имени файла", path.display()))?;
    let mut temporary_file_name = OsString::from(".");
    temporary_file_name.push(file_name);
    temporary_file_name.push(".tmp");
    let temporary_path = path.with_file_name(temporary_file_name);

    let result = (|| -> Result<()> {
        fs::write(&temporary_path, bytes)
            .with_context(|| format!("не удалось записать {}", temporary_path.display()))?;
        let permissions = fs::metadata(&path)
            .with_context(|| format!("не удалось прочитать права {}", path.display()))?
            .permissions();
        fs::set_permissions(&temporary_path, permissions)
            .with_context(|| format!("не удалось задать права {}", temporary_path.display()))?;
        fs::rename(&temporary_path, &path)
            .with_context(|| format!("не удалось заменить {}", path.display()))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary_path);
    }
    result
}

/// Читает CSV, считает кванты по профилям и возвращает итоговый CSV целиком
fn convolve_csv(
    input: impl Read,
    arguments: &Arguments,
    configuration: &ConvolutionConfiguration,
) -> Result<Vec<u8>> {
    let mut reader = csv::Reader::from_reader(input);
    let headers = reader
        .headers()
        .context("не удалось прочитать заголовок CSV")?
        .clone();

    let fatty_acid_index = column_index(&headers, &arguments.fatty_acid_column)?;
    let value_index = column_index(&headers, &arguments.value_column)?;
    if headers.iter().any(|header| header == arguments.column_name.as_str()) {
        bail!(
            "колонка {} уже есть во входном файле, задайте другое имя через --column-name",
            arguments.column_name
        );
    }

    let profile_columns: Vec<usize> = match &arguments.profile_columns {
        Some(names) => names
            .iter()
            .map(|name| column_index(&headers, name))
            .collect::<Result<Vec<usize>>>()?,
        None => (0..headers.len())
            .filter(|&index| {
                index != fatty_acid_index
                    && index != value_index
                    && !arguments
                        .ignore_columns
                        .iter()
                        .any(|name| name.as_str() == &headers[index])
            })
            .collect(),
    };

    let records = reader
        .records()
        .collect::<std::result::Result<Vec<csv::StringRecord>, csv::Error>>()
        .context("ошибка чтения CSV")?;

    // Профиль — строки с одинаковым ключом
    let mut profiles: HashMap<Vec<String>, Vec<usize>> = HashMap::new();
    for (row, record) in records.iter().enumerate() {
        let key: Vec<String> = profile_columns
            .iter()
            .map(|&index| record[index].to_string())
            .collect();
        profiles.entry(key).or_default().push(row);
    }
    let mut profile_rows: Vec<&Vec<usize>> = profiles.values().collect();
    profile_rows.sort_by_key(|rows| rows[0]);

    // Состояние считается один раз на профиль и записывается во все его строки
    let mut cells: Vec<String> = vec![String::new(); records.len()];
    for rows in profile_rows {
        let mut entries = Vec::with_capacity(rows.len());
        for &row in rows {
            entries.push(read_entry(
                &records[row],
                row,
                fatty_acid_index,
                value_index,
                arguments.epsilon,
            )?);
        }
        let state = convolve_profile(&entries, configuration).with_context(|| {
            format!("профиль, начинающийся с записи {}", rows[0] + 1)
        })?;
        if let Some(state) = state {
            let cell = match arguments.column_format {
                ColumnFormat::Ron => ron::to_string(&state)
                    .context("не удалось сериализовать состояние в RON")?,
                ColumnFormat::Compact => state.to_string(),
            };
            for &row in rows {
                cells[row] = cell.clone();
            }
        }
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(
        headers
            .iter()
            .chain(std::iter::once(arguments.column_name.as_str())),
    )?;
    for (record, cell) in records.iter().zip(&cells) {
        writer.write_record(record.iter().chain(std::iter::once(cell.as_str())))?;
    }
    writer
        .into_inner()
        .map_err(|error| anyhow::anyhow!("не удалось завершить запись CSV: {error}"))
}

fn column_index(headers: &csv::StringRecord, name: &str) -> Result<usize> {
    headers
        .iter()
        .position(|header| header == name)
        .with_context(|| format!("в CSV нет колонки {name}"))
}

fn read_entry(
    record: &csv::StringRecord,
    row: usize,
    fatty_acid_index: usize,
    value_index: usize,
    epsilon: f64,
) -> Result<ProfileEntry> {
    let fatty_acid_text = &record[fatty_acid_index];
    let fatty_acids = parse_fatty_acids(fatty_acid_text).with_context(|| {
        format!(
            "запись {}: не удалось разобрать колонку с жирной кислотой {fatty_acid_text:?}",
            row + 1
        )
    })?;
    let value_text = record[value_index].trim();
    let value = if value_text.is_empty() {
        None
    } else if value_text.eq_ignore_ascii_case("EPSILON") {
        Some(epsilon)
    } else {
        let value = value_text
            .parse::<f64>()
            .with_context(|| format!("запись {}: значение {value_text:?} не число", row + 1))?;
        if !value.is_finite() || value < 0.0 {
            bail!("запись {}: значение должно быть неотрицательным числом", row + 1);
        }
        Some(value)
    };
    Ok(ProfileEntry { fatty_acids, value })
}

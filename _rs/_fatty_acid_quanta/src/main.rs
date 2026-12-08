//! Добавляет в CSV колонку с квантами (свёртка профилей жирных кислот).
//! Описание алгоритма: fatty_acid_convolution_spec.md.

mod axis;
mod fatty_acid;
mod profile;
mod quantization;

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufWriter, Read, Write};
use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use clap::{Parser, ValueEnum};

use crate::axis::{Axis, AxisConfiguration, ChainLengthBoundaries, WindowScheme};
use crate::fatty_acid::parse_fatty_acid;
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
    /// Входной CSV (`-` — стандартный ввод)
    input: PathBuf,

    /// Выходной CSV (по умолчанию стандартный вывод)
    #[arg(short, long)]
    output: Option<PathBuf>,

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
    let configuration = ConvolutionConfiguration {
        axis_configuration,
        quanta_count: arguments.quanta_count,
        minimum_unsaturated_share: arguments.minimum_unsaturated_share,
    };

    let input: Box<dyn Read> = if arguments.input.to_str() == Some("-") {
        Box::new(io::stdin())
    } else {
        let file = File::open(&arguments.input)
            .with_context(|| format!("не удалось открыть {}", arguments.input.display()))?;
        Box::new(file)
    };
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
            entries.push(read_entry(&records[row], row, fatty_acid_index, value_index)?);
        }
        let state = convolve_profile(&entries, &configuration).with_context(|| {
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

    let output: Box<dyn Write> = match &arguments.output {
        Some(path) => {
            let file = File::create(path)
                .with_context(|| format!("не удалось создать {}", path.display()))?;
            Box::new(BufWriter::new(file))
        }
        None => Box::new(BufWriter::new(io::stdout())),
    };
    let mut writer = csv::Writer::from_writer(output);
    writer.write_record(
        headers
            .iter()
            .chain(std::iter::once(arguments.column_name.as_str())),
    )?;
    for (record, cell) in records.iter().zip(&cells) {
        writer.write_record(record.iter().chain(std::iter::once(cell.as_str())))?;
    }
    writer.flush()?;
    Ok(())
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
) -> Result<ProfileEntry> {
    let fatty_acid = parse_fatty_acid(&record[fatty_acid_index]).with_context(|| {
        format!("запись {}: не удалось разобрать колонку с жирной кислотой", row + 1)
    })?;
    let value_text = record[value_index].trim();
    let value = if value_text.is_empty() {
        None
    } else {
        let value = value_text
            .parse::<f64>()
            .with_context(|| format!("запись {}: значение {value_text:?} не число", row + 1))?;
        if !value.is_finite() || value < 0.0 {
            bail!("запись {}: значение должно быть неотрицательным числом", row + 1);
        }
        Some(value)
    };
    Ok(ProfileEntry { fatty_acid, value })
}

//! Таблица csv целиком в памяти: файлы каталога небольшие.

const BYTE_ORDER_MARK: char = '\u{feff}';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnding {
    Lf,
    CrLf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// Переводы строк, которые были в файле: при перезаписи сохраняются.
    pub line_ending: LineEnding,
    pub has_byte_order_mark: bool,
}

impl Table {
    /// Разбирает текст файла. Строка, в которой число полей отличается от
    /// заголовка, — ошибка (в тексте — номер строки).
    pub fn parse(text: &str) -> Result<Self, String> {
        let (has_byte_order_mark, text) = match text.strip_prefix(BYTE_ORDER_MARK) {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let line_ending = if text.contains("\r\n") {
            LineEnding::CrLf
        } else {
            LineEnding::Lf
        };
        let mut reader = csv::ReaderBuilder::new()
            .has_headers(true)
            .from_reader(text.as_bytes());
        let header: Vec<String> = reader
            .headers()
            .map_err(|error| error.to_string())?
            .iter()
            .map(str::to_owned)
            .collect();
        let mut rows = Vec::new();
        for record in reader.records() {
            let record = record.map_err(|error| error.to_string())?;
            rows.push(record.iter().map(str::to_owned).collect());
        }
        Ok(Self {
            header,
            rows,
            line_ending,
            has_byte_order_mark,
        })
    }

    /// Текст файла: кавычки только там, где они нужны, переводы строк как в
    /// исходном файле, без метки порядка байтов.
    pub fn render(&self) -> Result<String, String> {
        let terminator = match self.line_ending {
            LineEnding::CrLf => csv::Terminator::CRLF,
            LineEnding::Lf => csv::Terminator::Any(b'\n'),
        };
        let mut writer = csv::WriterBuilder::new()
            .terminator(terminator)
            .from_writer(Vec::new());
        writer
            .write_record(&self.header)
            .map_err(|error| error.to_string())?;
        for row in &self.rows {
            writer.write_record(row).map_err(|error| error.to_string())?;
        }
        let bytes = writer.into_inner().map_err(|error| error.to_string())?;
        String::from_utf8(bytes).map_err(|error| error.to_string())
    }

    pub fn column_position(&self, name: &str) -> Option<usize> {
        self.header.iter().position(|column| column.as_str() == name)
    }

    /// Значение колонки, если оно одинаково во всех строках (и строки есть).
    pub fn constant_value(&self, name: &str) -> Option<&str> {
        let position = self.column_position(name)?;
        let first = self.rows.first()?.get(position)?;
        self.rows
            .iter()
            .all(|row| row.get(position) == Some(first))
            .then_some(first.as_str())
    }

    /// Убирает пробелы по краям у всех ячеек (и заголовка). `true` — что-то изменилось.
    pub fn trim_cells(&mut self) -> bool {
        let mut changed = false;
        for cell in self
            .header
            .iter_mut()
            .chain(self.rows.iter_mut().flatten())
        {
            let trimmed = cell.trim().to_owned();
            if trimmed != *cell {
                *cell = trimmed;
                changed = true;
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "ID,Index,Value\r\n\"(doi:Some(\"\"10.1/a\"\"))\",1,0.5\r\n\"(doi:Some(\"\"10.1/a\"\"))\",1,\"1,2\"\r\n";

    #[test]
    fn round_trip_keeps_the_text() {
        let table = Table::parse(SAMPLE).unwrap();
        assert_eq!(table.header, ["ID", "Index", "Value"]);
        assert_eq!(table.rows.len(), 2);
        assert_eq!(table.rows[1][0], r#"(doi:Some("10.1/a"))"#);
        assert_eq!(table.rows[1][2], "1,2");
        assert_eq!(table.line_ending, LineEnding::CrLf);
        assert_eq!(table.render().unwrap(), SAMPLE);
    }

    #[test]
    fn unix_line_endings_are_kept() {
        let table = Table::parse("A,B\n1,2\n").unwrap();
        assert_eq!(table.line_ending, LineEnding::Lf);
        assert_eq!(table.render().unwrap(), "A,B\n1,2\n");
    }

    #[test]
    fn byte_order_mark_is_detected_and_dropped_on_render() {
        let table = Table::parse("\u{feff}A,B\n1,2\n").unwrap();
        assert!(table.has_byte_order_mark);
        assert_eq!(table.header, ["A", "B"]);
        assert_eq!(table.render().unwrap(), "A,B\n1,2\n");
    }

    #[test]
    fn rows_of_different_length_are_rejected() {
        assert!(Table::parse("A,B\n1\n").is_err());
    }

    #[test]
    fn constant_value() {
        let table = Table::parse("A,B\n1,x\n1,y\n").unwrap();
        assert_eq!(table.constant_value("A"), Some("1"));
        assert_eq!(table.constant_value("B"), None);
        assert_eq!(table.constant_value("C"), None);
    }

    #[test]
    fn trimming() {
        let mut table = Table::parse("A,B\n 1,x \n").unwrap();
        assert!(table.trim_cells());
        assert_eq!(table.rows[0], ["1", "x"]);
        assert!(!table.trim_cells());
    }
}

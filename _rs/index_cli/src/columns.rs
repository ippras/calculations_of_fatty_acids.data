//! Колонки csv-файлов каталога.

pub const ID: &str = "ID";
pub const INDEX: &str = "Index";
pub const YEAR: &str = "Year";
/// Необязательная произвольная строковая колонка.
pub const GROUP: &str = "Group";
pub const MONTH: &str = "Month";
pub const DAY: &str = "Day";
pub const GENUS: &str = "Genus";
pub const SPECIES: &str = "Species";
pub const NAME: &str = "Name";
pub const LIPID: &str = "Lipid";
pub const METHOD: &str = "Method";
pub const LABEL: &str = "Label";
pub const FATTY_ACID: &str = "FattyAcid";
pub const AREA: &str = "Area";
pub const RETENTION_TIME: &str = "RetentionTime";
pub const VALUE: &str = "Value";

/// Особое значение `Value`: компонент присутствует, но в следовых количествах
/// (ниже предела обнаружения). Это измеренное значение, в сумму оно даёт 0.
pub const TRACE_VALUE: &str = "EPSILON";

/// Порядок колонок текущего CSV-формата и для `--sort-columns`.
/// `Month`, `Day`, `Area` и `RetentionTime` необязательны; `ID` обязателен.
/// `Group` — отдельная свободная колонка: валидатор допускает её в любом месте,
/// сортировщик сохраняет её среди дополнительных колонок после стандартных.
pub const CSV_ORDER: &[&str] = &[
    ID, INDEX, YEAR, MONTH, DAY, GENUS, SPECIES, NAME, LIPID, METHOD, LABEL, FATTY_ACID,
    RETENTION_TIME, AREA, VALUE,
];

pub const SORT_ORDER: &[&str] = CSV_ORDER;

/// Возвращает `true` для колонок, которые могут отсутствовать в текущем формате CSV.
pub fn is_optional_csv_column(name: &str) -> bool {
    matches!(name, MONTH | DAY | AREA | RETENTION_TIME)
}

/// Канонический заголовок новой схемы. `Month` и `Day` необязательны:
/// проверка допускает отсутствие этих колонок, когда значений нет.
pub fn expected_header() -> Vec<&'static str> {
    vec![
        ID, INDEX, YEAR, MONTH, DAY, GENUS, SPECIES, NAME, LIPID, METHOD, LABEL,
        FATTY_ACID, VALUE,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_order_matches_the_requested_default() {
        assert_eq!(
            SORT_ORDER,
            &[
                ID, INDEX, YEAR, MONTH, DAY, GENUS, SPECIES, NAME, LIPID, METHOD, LABEL,
                FATTY_ACID, RETENTION_TIME, AREA, VALUE,
            ]
        );
    }

    #[test]
    fn date_columns_are_consecutive_and_stereospecific_column_is_gone() {
        let header = expected_header();
        assert_eq!(&header[2..5], &[YEAR, MONTH, DAY]);
        assert!(!header.contains(&"Date"));
        assert!(!header.contains(&"StereospecificNumbers"));
    }
}

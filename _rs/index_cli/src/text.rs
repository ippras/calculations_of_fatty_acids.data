//! Мелкие помощники для сообщений.

/// Значения в обратных кавычках через запятую; длинные списки обрезаются.
pub fn quote_list<'a>(values: impl IntoIterator<Item = &'a str>) -> String {
    const LIMIT: usize = 8;
    let values: Vec<&str> = values.into_iter().collect();
    let mut text = values
        .iter()
        .take(LIMIT)
        .map(|value| format!("`{value}`"))
        .collect::<Vec<_>>()
        .join(", ");
    if values.len() > LIMIT {
        text.push_str(", ...");
    }
    text
}

/// Путь внутри каталога: `directory/name` (для корня — просто `name`).
pub fn join(directory: &str, name: &str) -> String {
    if directory.is_empty() {
        name.to_owned()
    } else {
        format!("{directory}/{name}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_is_quoted_and_truncated() {
        assert_eq!(quote_list(["a", "b"]), "`a`, `b`");
        let many: Vec<String> = (0..10).map(|number| number.to_string()).collect();
        let text = quote_list(many.iter().map(String::as_str));
        assert!(text.ends_with(", ..."));
        assert!(text.contains("`7`") && !text.contains("`8`"));
    }

    #[test]
    fn join_handles_the_root() {
        assert_eq!(join("", "a.csv"), "a.csv");
        assert_eq!(join("X", "a.csv"), "X/a.csv");
    }
}

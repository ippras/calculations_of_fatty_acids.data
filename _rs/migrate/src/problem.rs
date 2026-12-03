//! Найденные проблемы и их вывод.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// Файл или каталог некорректен: код возврата 1.
    Error,
    /// Подозрительно, но не мешает: код возврата не меняется.
    Warning,
}

#[derive(Debug, Clone)]
pub struct Problem {
    pub severity: Severity,
    /// Путь относительно корня (для проблем всего каталога — путь каталога).
    pub file: String,
    pub message: String,
}

impl Problem {
    pub fn error(file: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Error,
            file: file.into(),
            message: message.into(),
        }
    }

    pub fn warning(file: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Warning,
            file: file.into(),
            message: message.into(),
        }
    }

    /// Строка для лога. В GitHub Actions — аннотация, которая подсвечивается в PR.
    pub fn render(&self, github_actions: bool) -> String {
        let level = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        if github_actions {
            format!(
                "::{level} file={}::{}",
                escape_property(&self.file),
                escape_data(&self.message)
            )
        } else {
            format!("{level}: {}: {}", self.file, self.message)
        }
    }
}

pub fn has_errors(problems: &[Problem]) -> bool {
    problems
        .iter()
        .any(|problem| problem.severity == Severity::Error)
}

/// Экранирование текста команды GitHub Actions. Имена файлов каталога содержат
/// `{`, `=` и запятые (`{Lipid=Total}{Name=A, B}.csv`), поэтому без экранирования
/// аннотация ломается.
fn escape_data(text: &str) -> String {
    text.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

fn escape_property(text: &str) -> String {
    escape_data(text).replace(':', "%3A").replace(',', "%2C")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_rendering() {
        let problem = Problem::error("A/b.csv", "broken");
        assert_eq!(problem.render(false), "error: A/b.csv: broken");
    }

    #[test]
    fn github_annotation_is_escaped() {
        let problem = Problem::warning("A/{Name=x, y}.csv", "line\nbreak");
        assert_eq!(
            problem.render(true),
            "::warning file=A/{Name=x%2C y}.csv::line%0Abreak"
        );
    }

    #[test]
    fn errors_are_detected() {
        assert!(!has_errors(&[Problem::warning("a", "b")]));
        assert!(has_errors(&[Problem::warning("a", "b"), Problem::error("c", "d")]));
    }
}

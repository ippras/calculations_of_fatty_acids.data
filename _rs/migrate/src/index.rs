//! Разбор и сравнение значений колонки `Index`.
//!
//! Индекс — одна или несколько целочисленных частей, разделённых точками:
//! `1`, `2.1`, `4.2.1.8`. Части могут быть произвольной длины, поэтому
//! сравнение выполняется по десятичным строкам, без ограничения `u64`.

use std::cmp::Ordering;

/// Возвращает части корректного индекса. Пустые части и любые нецифровые
/// символы (кроме разделяющих точек) запрещены.
pub fn segments(value: &str) -> Option<Vec<&str>> {
    if value.is_empty() {
        return None;
    }

    let parts: Vec<&str> = value.split('.').collect();
    if parts
        .iter()
        .any(|part| part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return None;
    }

    Some(parts)
}

pub fn is_valid(value: &str) -> bool {
    segments(value).is_some()
}

/// Есть ли ведущий ноль хотя бы в одной части (`02.1`, `1.03`).
pub fn has_leading_zero(value: &str) -> bool {
    segments(value).is_some_and(|parts| {
        parts
            .iter()
            .any(|part| part.len() > 1 && part.starts_with('0'))
    })
}

/// Сравнивает корректные индексы как последовательности чисел.
/// Например: `2.2 < 2.10 < 3 < 3.1`. Для некорректных значений использует
/// обычное строковое сравнение, чтобы сортировка оставалась полной.
pub fn compare(left: &str, right: &str) -> Ordering {
    let (Some(left_parts), Some(right_parts)) = (segments(left), segments(right)) else {
        return left.cmp(right);
    };

    for (left_part, right_part) in left_parts.iter().zip(&right_parts) {
        let ordering = compare_part(left_part, right_part);
        if ordering != Ordering::Equal {
            return ordering;
        }
    }

    left_parts
        .len()
        .cmp(&right_parts.len())
        // Различные записи вроде `01` и `1` остаются строго упорядоченными.
        .then_with(|| left.cmp(right))
}

fn compare_part(left: &str, right: &str) -> Ordering {
    let left_normalized = normalize_part(left);
    let right_normalized = normalize_part(right);
    left_normalized
        .len()
        .cmp(&right_normalized.len())
        .then_with(|| left_normalized.cmp(right_normalized))
        .then_with(|| left.cmp(right))
}

fn normalize_part(part: &str) -> &str {
    let normalized = part.trim_start_matches('0');
    if normalized.is_empty() {
        "0"
    } else {
        normalized
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_arbitrarily_deep_numeric_indices() {
        for value in ["1", "2.1", "4.2.1.8", "12345678901234567890.3.4.5.6"] {
            assert!(is_valid(value), "{value}");
        }
    }

    #[test]
    fn rejects_empty_or_non_numeric_parts() {
        for value in ["", ".1", "1.", "1..2", "1.a", "1,2", " 1.2"] {
            assert!(!is_valid(value), "{value}");
        }
    }

    #[test]
    fn finds_leading_zero_in_any_component() {
        assert!(has_leading_zero("01.2"));
        assert!(has_leading_zero("1.02.3"));
        assert!(!has_leading_zero("1.2.3"));
        assert!(!has_leading_zero("1..2"));
    }

    #[test]
    fn compares_components_numerically_and_by_depth() {
        let mut values = ["10", "2.10", "2.2", "2", "2.1", "1.10", "1.2"];
        values.sort_by(|left, right| compare(left, right));
        assert_eq!(values, ["1.2", "1.10", "2", "2.1", "2.2", "2.10", "10"]);
    }

    #[test]
    fn compares_numbers_larger_than_u64() {
        assert_eq!(
            compare("99999999999999999999.9", "100000000000000000000.1"),
            Ordering::Less
        );
    }
}

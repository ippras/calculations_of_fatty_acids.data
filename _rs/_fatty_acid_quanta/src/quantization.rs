//! Квантование долей до целого числа квантов (спецификация свёртки, раздел 3).
//!
//! Принцип сообщающихся сосудов: сумма квантов всегда равна `N`
//! (`quanta_count`). Из всех состояний с такой суммой выбирается то, у
//! которого ошибка минимальна. Это метод наибольших остатков (метод Гамильтона).

use std::collections::BTreeMap;

/// Остатки и доли сравниваются с точностью 1e-9, чтобы шум float
/// не ломал детерминированность при ничьих.
const TIE_RESOLUTION: f64 = 1e9;

fn rounded(value: f64) -> i64 {
    (value * TIE_RESOLUTION).round() as i64
}

/// Распределяет `quanta_count` квантов по категориям пропорционально
/// `values` (масштаб значений не важен, нормировка внутри).
///
/// 1. `quota = share × N`, где `share` — доля категории.
/// 2. Каждая категория получает `floor(quota)`.
/// 3. Свободные кванты `N − Σ floor(quota)` получают категории с наибольшим
///    остатком `quota − floor(quota)`.
/// 4. Ничья по остатку: сначала большая доля, затем естественный порядок
///    ключей (`Ord`).
///
/// Возвращает все категории из `values`, в том числе с нулём квантов.
/// Если сумма значений не положительна, все категории получают 0.
pub fn quantize<K: Ord + Copy>(values: &BTreeMap<K, f64>, quanta_count: u32) -> BTreeMap<K, u32> {
    let total: f64 = values.values().sum();
    let mut quanta: BTreeMap<K, u32> = BTreeMap::new();
    // (ключ, остаток, доля), обход BTreeMap уже даёт естественный порядок
    let mut candidates: Vec<(K, i64, i64)> = Vec::with_capacity(values.len());
    let mut assigned: u32 = 0;

    for (&key, &value) in values {
        let share = if total > 0.0 { value / total } else { 0.0 };
        let quota = share * f64::from(quanta_count);
        let whole = quota.floor();
        let whole_quanta = whole as u32;
        assigned += whole_quanta;
        quanta.insert(key, whole_quanta);
        candidates.push((key, rounded(quota - whole), rounded(share * 100.0)));
    }
    if total <= 0.0 {
        return quanta;
    }

    let free = quanta_count.saturating_sub(assigned) as usize;
    // sort_by стабильна: при полной ничьей остаётся естественный порядок
    candidates.sort_by(|left, right| right.1.cmp(&left.1).then(right.2.cmp(&left.2)));
    for (key, _, _) in candidates.into_iter().take(free) {
        if let Some(count) = quanta.get_mut(&key) {
            *count += 1;
        }
    }
    quanta
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quantized(values: &[f64], quanta_count: u32) -> Vec<u32> {
        let map: BTreeMap<usize, f64> = values.iter().copied().enumerate().collect();
        quantize(&map, quanta_count).into_values().collect()
    }

    // Примеры из спецификации (классы SFA / MUFA / PUFA, N = 4)
    #[test]
    fn olive() {
        assert_eq!(quantized(&[15.4, 74.5, 10.1], 4), vec![1, 3, 0]);
    }

    #[test]
    fn rapeseed() {
        assert_eq!(quantized(&[7.9, 61.2, 30.9], 4), vec![0, 3, 1]);
    }

    #[test]
    fn soybean() {
        assert_eq!(quantized(&[15.7, 24.3, 60.0], 4), vec![1, 1, 2]);
    }

    #[test]
    fn chia() {
        assert_eq!(quantized(&[10.2, 7.4, 82.4], 4), vec![1, 0, 3]);
    }

    #[test]
    fn sea_buckthorn() {
        assert_eq!(quantized(&[28.3, 47.3, 24.5], 4), vec![1, 2, 1]);
    }

    #[test]
    fn coconut_length_classes() {
        assert_eq!(quantized(&[62.0, 38.0], 4), vec![2, 2]);
    }

    #[test]
    fn scale_does_not_matter() {
        assert_eq!(quantized(&[0.154, 0.745, 0.101], 4), vec![1, 3, 0]);
    }

    #[test]
    fn tie_goes_to_natural_order() {
        // квоты 1,5 / 1,5 / 1: один свободный квант, остатки равны
        assert_eq!(quantized(&[37.5, 37.5, 25.0], 4), vec![2, 1, 1]);
    }

    #[test]
    fn sum_is_always_quanta_count() {
        let values = [3.3, 18.1, 0.4, 27.7, 11.0, 39.5];
        for quanta_count in 1..=16 {
            let sum: u32 = quantized(&values, quanta_count).iter().sum();
            assert_eq!(sum, quanta_count);
        }
    }

    #[test]
    fn zero_share_gets_nothing() {
        assert_eq!(quantized(&[50.0, 0.0, 50.0], 4), vec![2, 0, 2]);
    }

    #[test]
    fn empty_and_zero_profiles() {
        assert_eq!(quantized(&[], 4), Vec::<u32>::new());
        assert_eq!(quantized(&[0.0, 0.0], 4), vec![0, 0]);
    }
}

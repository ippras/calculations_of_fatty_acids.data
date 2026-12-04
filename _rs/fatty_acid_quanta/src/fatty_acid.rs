//! Жирная кислота, как она сериализована в колонке CSV (RON).
//!
//! Локальное зеркало типа из основного проекта: нужны только длина цепи и
//! положения связей. Если в проекте есть собственный тип, этот модуль можно
//! заменить на `use` из него.

use anyhow::Result;
use serde::de::IgnoredAny;
use serde::Deserialize;

/// Ненасыщенная связь.
#[derive(Debug, Deserialize)]
pub struct UnsaturatedBond {
    /// Δ-положение: номер атома углерода от карбоксильного конца,
    /// с которого начинается связь (`position:9` — Δ9).
    pub position: u8,
    /// Вид связи (`Double(Cis)` и т. д.) для свёртки не нужен.
    #[allow(dead_code)]
    pub kind: IgnoredAny,
}

#[derive(Debug, Deserialize)]
pub struct FattyAcid {
    /// Число атомов углерода в цепи, включая карбоксильный (nCFA).
    pub chain_length: u8,
    pub unsaturated_bonds: Vec<UnsaturatedBond>,
}

#[cfg(test)]
impl FattyAcid {
    pub fn new(chain_length: u8, positions: &[u8]) -> Self {
        Self {
            chain_length,
            unsaturated_bonds: positions
                .iter()
                .map(|&position| UnsaturatedBond {
                    position,
                    kind: IgnoredAny,
                })
                .collect(),
        }
    }
}

/// Разбирает ячейку колонки с кислотой. Ожидается список из одной кислоты,
/// как в `[(chain_length:16,unsaturated_bonds:[])]`; одиночная структура
/// без списка тоже принимается.
pub fn parse_fatty_acid(text: &str) -> Result<FattyAcid> {
    match ron::from_str::<Vec<FattyAcid>>(text) {
        Ok(mut list) => {
            if list.len() == 1 {
                Ok(list.remove(0))
            } else {
                anyhow::bail!("ожидается ровно одна кислота, найдено {}", list.len())
            }
        }
        Err(list_error) => {
            ron::from_str::<FattyAcid>(text).map_err(|_| anyhow::Error::from(list_error))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_saturated_acid() {
        let acid = parse_fatty_acid("[(chain_length:16,unsaturated_bonds:[])]").unwrap();
        assert_eq!(acid.chain_length, 16);
        assert!(acid.unsaturated_bonds.is_empty());
    }

    #[test]
    fn parses_polyunsaturated_acid() {
        let text = "[(chain_length:18,unsaturated_bonds:[(position:9,kind:Double(Cis)),(position:12,kind:Double(Cis))])]";
        let acid = parse_fatty_acid(text).unwrap();
        assert_eq!(acid.chain_length, 18);
        let positions: Vec<u8> = acid.unsaturated_bonds.iter().map(|bond| bond.position).collect();
        assert_eq!(positions, vec![9, 12]);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_fatty_acid("не RON").is_err());
    }
}

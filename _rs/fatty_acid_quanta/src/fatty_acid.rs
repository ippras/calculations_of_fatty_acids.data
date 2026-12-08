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

/// Разбирает ячейку колонки с кислотами: список кислот, как в
/// `[(chain_length:16,unsaturated_bonds:[])]`. Кислот может быть несколько.
/// Пустая ячейка даёт пустой список; одиночная структура без списка тоже
/// принимается.
pub fn parse_fatty_acids(text: &str) -> Result<Vec<FattyAcid>> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    match ron::from_str::<Vec<FattyAcid>>(text) {
        Ok(list) => Ok(list),
        Err(list_error) => ron::from_str::<FattyAcid>(text)
            .map(|single| vec![single])
            .map_err(|_| anyhow::Error::from(list_error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_saturated_acid() {
        let acids = parse_fatty_acids("[(chain_length:16,unsaturated_bonds:[])]").unwrap();
        assert_eq!(acids.len(), 1);
        assert_eq!(acids[0].chain_length, 16);
        assert!(acids[0].unsaturated_bonds.is_empty());
    }

    #[test]
    fn parses_polyunsaturated_acid() {
        let text = "[(chain_length:18,unsaturated_bonds:[(position:9,kind:Double(Cis)),(position:12,kind:Double(Cis))])]";
        let acids = parse_fatty_acids(text).unwrap();
        assert_eq!(acids.len(), 1);
        assert_eq!(acids[0].chain_length, 18);
        let positions: Vec<u8> = acids[0]
            .unsaturated_bonds
            .iter()
            .map(|bond| bond.position)
            .collect();
        assert_eq!(positions, vec![9, 12]);
    }

    #[test]
    fn parses_several_acids() {
        let text = "[(chain_length:16,unsaturated_bonds:[]),(chain_length:18,unsaturated_bonds:[])]";
        let acids = parse_fatty_acids(text).unwrap();
        let chain_lengths: Vec<u8> = acids.iter().map(|acid| acid.chain_length).collect();
        assert_eq!(chain_lengths, vec![16, 18]);
    }

    #[test]
    fn empty_cell_gives_no_acids() {
        assert!(parse_fatty_acids("").unwrap().is_empty());
        assert!(parse_fatty_acids("  ").unwrap().is_empty());
        assert!(parse_fatty_acids("[]").unwrap().is_empty());
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_fatty_acids("не RON").is_err());
    }
}

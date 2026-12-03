//! Содержимое колонки `FattyAcid`: ron-список жирных кислот. Обычно в нём одна
//! кислота, но бывает смесь похожих:
//! `[(chain_length:18,unsaturated_bonds:[(position:9,kind:Double(Cis))])]`.
//!
//! Типы повторяют `FattyAcid`, `UnsaturatedBond`, `UnsaturatedBondKind` и
//! `Geometry` из крейта жирных кислот (serde без переименований, имена полей
//! и вариантов как в Rust). Для двойной связи геометрия — `Option<Geometry>`:
//! в RON `Double(Cis)` / `Double(Trans)` означают `Some`, `Double(None)` — `None`
//! (геометрия не указана или неприменима).
//! Там `unsaturated_bonds` — `Cow<'static, [_]>`, здесь `Vec`: в ron это один и
//! тот же список.
//!
//! Пустая ячейка (не `[]`) означает отсутствие значения (`None`): так кодируются
//! неопознанные компоненты. В этом случае `Label` также должен быть пустым; это
//! проверяет `check.rs`.

use serde::{Deserialize, Serialize};

/// RON options shared by every parser/serializer that reads or writes `FattyAcid`.
/// `IMPLICIT_SOME` makes `Double(Cis)` and `Double(Trans)` deserialize as
/// `Double(Some(Cis))` / `Double(Some(Trans))`, while preserving `Double(None)`.
pub(crate) fn ron_options() -> ron::Options {
    ron::Options::default()
        .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Geometry {
    Cis,
    Trans,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum UnsaturatedBondKind {
    /// `Some(Cis)` / `Some(Trans)` задаёт геометрию; `None` — геометрия не указана
    /// или неприменима. В RON `Some` не пишется: `Double(Cis)`, `Double(Trans)`
    /// или `Double(None)`.
    Double(Option<Geometry>),
    /// Буква `a` в α-нотации.
    Triple,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnsaturatedBond {
    pub position: u8,
    pub kind: UnsaturatedBondKind,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FattyAcid {
    pub chain_length: u8,
    pub unsaturated_bonds: Vec<UnsaturatedBond>,
}

impl FattyAcid {
    /// Разбирает ячейку как ron-список жирных кислот.
    pub fn parse_list(text: &str) -> Result<Vec<Self>, String> {
        ron_options()
            .from_str(text)
            .map_err(|error| error.to_string())
    }

    /// Смысловая проверка поверх формата: связь стоит между атомами цепи.
    pub fn problem(&self) -> Option<String> {
        if self.chain_length == 0 {
            return Some("has zero `chain_length`".to_owned());
        }
        self.unsaturated_bonds
            .iter()
            .find(|bond| bond.position == 0 || bond.position >= self.chain_length)
            .map(|bond| {
                format!(
                    "has a bond at `position` {}, outside 1..{} for `chain_length` {}",
                    bond.position,
                    self.chain_length - 1,
                    self.chain_length
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLEIC: &str = "[(chain_length:18,unsaturated_bonds:[(position:9,kind:Double(Cis))])]";

    #[test]
    fn ron_list_is_parsed() {
        let list = FattyAcid::parse_list(OLEIC).unwrap();
        assert_eq!(
            list,
            [FattyAcid {
                chain_length: 18,
                unsaturated_bonds: vec![UnsaturatedBond {
                    position: 9,
                    kind: UnsaturatedBondKind::Double(Some(Geometry::Cis)),
                }],
            }]
        );
        assert_eq!(list[0].problem(), None);
        assert!(FattyAcid::parse_list("[(chain_length: 16, unsaturated_bonds: [])]").is_ok());
    }

    #[test]
    fn option_geometry_uses_compact_ron_syntax() {
        let cis = FattyAcid {
            chain_length: 18,
            unsaturated_bonds: vec![UnsaturatedBond {
                position: 9,
                kind: UnsaturatedBondKind::Double(Some(Geometry::Cis)),
            }],
        };
        let unspecified = FattyAcid {
            chain_length: 18,
            unsaturated_bonds: vec![UnsaturatedBond {
                position: 17,
                kind: UnsaturatedBondKind::Double(None),
            }],
        };

        let cis_ron = ron_options().to_string(&[cis]).unwrap();
        let unspecified_ron = ron_options().to_string(&[unspecified]).unwrap();
        assert!(cis_ron.contains("Double(Cis)"));
        assert!(!cis_ron.contains("Some"));
        assert!(unspecified_ron.contains("Double(None)"));
    }

    #[test]
    fn bond_kinds() {
        let list = FattyAcid::parse_list(
            "[(chain_length:18,unsaturated_bonds:[(position:17,kind:Double(None)),(position:9,kind:Triple)])]",
        )
        .unwrap();
        assert_eq!(
            list[0].unsaturated_bonds[0].kind,
            UnsaturatedBondKind::Double(None)
        );
        assert_eq!(list[0].unsaturated_bonds[1].kind, UnsaturatedBondKind::Triple);
        let trans = FattyAcid::parse_list(
            "[(chain_length:18,unsaturated_bonds:[(position:9,kind:Double(Trans))])]",
        )
        .unwrap();
        assert_eq!(
            trans[0].unsaturated_bonds[0].kind,
            UnsaturatedBondKind::Double(Some(Geometry::Trans))
        );
    }

    #[test]
    fn mixture_is_a_list_of_several() {
        let list = FattyAcid::parse_list(
            "[(chain_length:18,unsaturated_bonds:[(position:9,kind:Double(Cis))]),(chain_length:18,unsaturated_bonds:[(position:11,kind:Double(Cis))])]",
        )
        .unwrap();
        assert_eq!(list.len(), 2);
        assert_ne!(list[0], list[1]);
    }

    #[test]
    fn old_formats_are_not_valid() {
        // одиночное значение, старые имена, json
        assert!(FattyAcid::parse_list("(chain_length:18,unsaturated_bonds:[])").is_err());
        assert!(FattyAcid::parse_list("[(Carbon:18,Indices:[])]").is_err());
        assert!(FattyAcid::parse_list(r#"[{"chain_length":18,"unsaturated_bonds":[]}]"#).is_err());
    }

    #[test]
    fn unknown_fields_and_variants_are_rejected() {
        assert!(FattyAcid::parse_list("[(chain_length:18,unsaturated_bonds:[],extra:1)]").is_err());
        assert!(FattyAcid::parse_list(
            "[(chain_length:18,unsaturated_bonds:[(position:9,kind:Double(Bent))])]"
        )
        .is_err());
        // u8: 300 не помещается
        assert!(FattyAcid::parse_list("[(chain_length:300,unsaturated_bonds:[])]").is_err());
    }

    #[test]
    fn bond_must_be_inside_the_chain() {
        let list = FattyAcid::parse_list(
            "[(chain_length:18,unsaturated_bonds:[(position:18,kind:Triple)])]",
        )
        .unwrap();
        assert!(list[0].problem().unwrap().contains("outside 1..17"));
        assert!(FattyAcid::parse_list("[(chain_length:0,unsaturated_bonds:[])]").unwrap()[0]
            .problem()
            .is_some());
    }
}

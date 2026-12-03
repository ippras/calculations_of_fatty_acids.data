//! Тривиальные названия жирных кислот из всех файлов `data/*.en.ron`.
//!
//! Список файлов формируется в `build.rs` и вшивается в бинарь. Файлы
//! обрабатываются в лексикографическом порядке имён; записи с одинаковым
//! структурным ключом объединяются, а повторяющиеся названия удаляются. Поэтому
//! первое название из первого подходящего файла имеет наивысший приоритет.
//!
//! Ключ — сама структура `FattyAcid`. Связи сортируются по `position` перед
//! сопоставлением, поэтому порядок элементов в RON-списке не имеет значения.

use crate::fatty_acid::FattyAcid;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashMap},
    sync::OnceLock,
};

include!(concat!(env!("OUT_DIR"), "/names_ron_files.rs"));

#[derive(Debug, Deserialize, Default)]
struct AcidNames {
    #[serde(default)]
    names: Vec<Name>,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct Name {
    text: String,
}

/// Основное тривиальное название кислоты. `None`, если ключа или имени нет в RON.
pub fn common_name(fatty_acid: &FattyAcid) -> Option<&'static str> {
    common_names()
        .get(&canonical_key(fatty_acid.clone()))
        .map(String::as_str)
}

/// Канонический структурный ключ: связи отсортированы по позиции.
fn canonical_key(mut fatty_acid: FattyAcid) -> FattyAcid {
    fatty_acid
        .unsaturated_bonds
        .sort_by_key(|bond| bond.position);
    fatty_acid
}

fn common_names() -> &'static HashMap<FattyAcid, String> {
    static NAMES: OnceLock<HashMap<FattyAcid, String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        merge_name_files(NAME_FILES)
            .into_iter()
            .filter_map(|(key, names)| names.into_iter().next().map(|name| (key, name.text)))
            .collect()
    })
}

/// Объединяет словари, сохраняя порядок файлов и названий.
/// Для одинакового структурного ключа списки `names` конкатенируются;
/// одинаковый `text` внутри одного ключа добавляется только один раз.
fn merge_name_files(files: &[(&str, &str)]) -> HashMap<FattyAcid, Vec<Name>> {
    let mut merged: HashMap<FattyAcid, Vec<Name>> = HashMap::new();

    for (file_name, contents) in files {
        // Each dictionary declares `#![enable(implicit_some)]` in its own RON header.
        let entries: BTreeMap<FattyAcid, AcidNames> = ron::from_str(contents)
            .unwrap_or_else(|error| panic!("invalid {file_name}: {error}"));

        for (key, entry) in entries {
            let names = merged.entry(canonical_key(key)).or_default();
            for name in entry.names {
                if !name.text.trim().is_empty()
                    && !names.iter().any(|existing| existing.text == name.text)
                {
                    names.push(name);
                }
            }
        }
    }

    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fatty_acid::{Geometry, UnsaturatedBond, UnsaturatedBondKind};

    fn acid(chain_length: u8, bonds: &[(u8, char)]) -> FattyAcid {
        FattyAcid {
            chain_length,
            unsaturated_bonds: bonds
                .iter()
                .map(|&(position, kind)| UnsaturatedBond {
                    position,
                    kind: match kind {
                        'c' => UnsaturatedBondKind::Double(Some(Geometry::Cis)),
                        't' => UnsaturatedBondKind::Double(Some(Geometry::Trans)),
                        'e' => UnsaturatedBondKind::Double(None),
                        _ => UnsaturatedBondKind::Triple,
                    },
                })
                .collect(),
        }
    }

    #[test]
    fn keys_are_structural_and_bonds_are_sorted() {
        assert_eq!(canonical_key(acid(16, &[])), acid(16, &[]));
        assert_eq!(
            canonical_key(acid(18, &[(12, 'c'), (9, 'c')])),
            acid(18, &[(9, 'c'), (12, 'c')])
        );
    }

    #[test]
    fn ron_option_is_compact_and_well_known_names_are_found() {
        // В RON `Double(Cis)` десериализуется как `Double(Some(Cis))`;
        // `Double(None)` соответствует отсутствующей геометрии.
        assert_eq!(common_name(&acid(16, &[])), Some("Palmitic"));
        assert_eq!(common_name(&acid(18, &[(9, 'c')])), Some("Oleic"));
        assert_eq!(common_name(&acid(18, &[(9, 't')])), Some("Elaidic"));
        assert_eq!(
            common_name(&acid(18, &[(9, 'c'), (12, 'c')])),
            Some("Linoleic")
        );
        assert_eq!(
            common_name(&acid(18, &[(9, 'c'), (12, 'c'), (15, 'c')])),
            Some("α-Linolenic")
        );
        assert_eq!(common_name(&acid(3, &[(2, 'a')])), Some("Propiolic"));
        assert_eq!(common_name(&acid(3, &[(2, 'e')])), Some("Acrylic"));
        assert_eq!(
            common_name(&acid(
                22,
                &[(4, 'c'), (7, 'c'), (10, 'c'), (13, 'c'), (16, 'c'), (19, 'c')]
            )),
            Some("Docosahexaenoic")
        );
    }

    #[test]
    fn first_name_is_used_and_abbreviations_are_not_names() {
        // Порядок `names` задаёт приоритет; аббревиатура ALA не заменяет название.
        assert_eq!(
            common_name(&acid(18, &[(9, 'c'), (12, 'c'), (15, 'c')])),
            Some("α-Linolenic")
        );
    }

    #[test]
    fn structural_keys_with_different_bond_order_are_merged() {
        let first = r#"#![enable(implicit_some)]
        {
            (chain_length: 18, unsaturated_bonds: [
                (position: 12, kind: Double(Cis)),
                (position: 9, kind: Double(Cis)),
            ]): (names: [(text: "Linoleic"), (text: "Linolic acid")]),
        }"#;
        let second = r#"#![enable(implicit_some)]
        {
            (chain_length: 18, unsaturated_bonds: [
                (position: 9, kind: Double(Cis)),
                (position: 12, kind: Double(Cis)),
            ]): (names: [(text: "Linoleic"), (text: "Octadecadienoic")]),
            (chain_length: 18, unsaturated_bonds: [
                (position: 9, kind: Double(Cis)),
                (position: 12, kind: Double(None)),
            ]): (names: [(text: "Mixed geometry")]),
        }"#;

        let merged = merge_name_files(&[("a.en.ron", first), ("b.en.ron", second)]);
        let linoleic = merged.get(&acid(18, &[(9, 'c'), (12, 'c')])).unwrap();
        assert_eq!(
            linoleic.iter().map(|name| name.text.as_str()).collect::<Vec<_>>(),
            ["Linoleic", "Linolic acid", "Octadecadienoic"]
        );
        assert!(merged.contains_key(&acid(18, &[(9, 'c'), (12, 'e')])));
    }

    #[test]
    fn all_en_ron_files_are_included_in_stable_filename_order() {
        assert!(!NAME_FILES.is_empty());
        assert!(NAME_FILES.iter().any(|(name, _)| *name == "names.en.ron"));
        assert!(NAME_FILES.iter().any(|(name, _)| *name == "aocs.org.en.ron"));
        assert!(NAME_FILES.windows(2).all(|pair| pair[0].0 < pair[1].0));
        assert!(NAME_FILES.iter().all(|(_, contents)| {
            contents.starts_with("#![enable(implicit_some)]")
        }));
    }

    #[test]
    fn unknown_acids_and_entries_without_names_have_no_name() {
        assert_eq!(common_name(&acid(40, &[])), None);
        assert!(common_names().values().all(|name| !name.is_empty()));
    }

    #[test]
    fn merged_ron_dictionaries_form_a_nonempty_database() {
        let names = common_names();
        assert!(names.len() > 150);
        assert!(names.contains_key(&acid(18, &[(9, 'c'), (12, 'c')])));
        assert!(names.contains_key(&acid(
            22,
            &[(4, 'c'), (7, 'c'), (10, 'c'), (13, 'c'), (16, 'c'), (19, 'c')]
        )));
    }
}

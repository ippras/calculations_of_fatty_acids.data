//! Генерация корневого README.md и, опционально, промежуточных README.md (`--readme`).
//!
//! Формат и состав записей описаны в `README.md`; без `--intermediate` в корне создаётся
//! один сводный файл, с `--intermediate` добавляются README.md во всех папках на пути к CSV.

use std::path::Path;

pub const FILE_NAME: &str = "README.md";

pub fn apply(root: &Path, write_intermediate: bool) -> crate::readme_index::SyncReport {
    crate::readme_index::apply_named(root, FILE_NAME, write_intermediate)
}

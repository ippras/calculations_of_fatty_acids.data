//! Генерация README.md для папок с CSV и сводного README.md в корне (`--readme`).
//!
//! Формат и состав записей описаны в `README.md`; команда создаёт только этот файл
//! и ссылки на `README.md` в сводном документе.

use std::path::Path;

pub const FILE_NAME: &str = "README.md";

pub fn apply(root: &Path) -> crate::readme_index::SyncReport {
    crate::readme_index::apply_named(root, FILE_NAME)
}

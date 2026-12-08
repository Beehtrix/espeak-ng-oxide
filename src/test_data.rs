//! The repository's data for unit tests: `None` only when `espeak-ng-data/` is absent.

use std::convert::Infallible;
use std::path::{Path, PathBuf};

use crate::translate::Translator;
use crate::{EspeakNg, Result};

#[path = "../tests/repo_data/mod.rs"]
mod repo_data;

pub(crate) fn dir() -> Option<PathBuf> {
    repo_data::load(|dir| Ok::<_, Infallible>(dir.to_path_buf()))
}

pub(crate) fn load<T>(build: impl FnOnce(&Path) -> Result<T>) -> Option<T> {
    repo_data::load(build)
}

pub(crate) fn engine(lang: &str) -> Option<EspeakNg> {
    load(|dir| EspeakNg::with_data_dir(lang, dir))
}

pub(crate) fn translator(lang: &str) -> Option<Translator> {
    load(|dir| Translator::new(lang, Some(dir)))
}

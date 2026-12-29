//! Everything the mod manager does to files and the network. The window only calls into this.
pub mod catalog;
pub mod commands;
pub mod game;
pub mod install;
pub mod manager;
pub mod own;
pub mod releases;
pub mod switch;

pub type Result<T> = std::result::Result<T, String>;

pub(crate) fn why<E: std::fmt::Display>(what: impl std::fmt::Display) -> impl FnOnce(E) -> String {
    let what = what.to_string();
    move |e| format!("{what}: {e}")
}

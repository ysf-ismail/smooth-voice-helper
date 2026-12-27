//! Our own build does not update itself: it asks nobody, fetches nothing and never swaps its own file.
//! A newer version is read, built and installed by hand. What is left here keeps the rest of the
//! program as it was.
use crate::jobs::{Link, Msg};
use smooth_core::i18n::tr;
use smooth_core::release::Release;
use std::path::{Path, PathBuf};

/// What came of looking for a new version.
#[allow(dead_code)]
pub enum Answer {
    Newest(Release),
    /// There is no release, or none this program could use.
    Nothing,
    Silence,
}

/// What is remembered between two runs.
pub fn memory_file() -> PathBuf {
    crate::app::file("update.json")
}
fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
/// The files next to the program that updating needs: the one to come and the one before.
fn new(exe: &Path) -> PathBuf {
    exe.with_extension("new.exe")
}
fn old(exe: &Path) -> PathBuf {
    exe.with_extension("old.exe")
}
/// Once nobody needs them any more.
pub fn clean() {
    for f in [new(&exe()), old(&exe())] {
        let _ = std::fs::remove_file(f);
    }
}

/// There is never anything newer: nobody is asked.
pub fn look(link: &Link) {
    link.send(Msg::Release(Answer::Nothing));
}
/// Never fetches anything.
pub fn fetch(link: &Link) {
    link.send(Msg::Updated(Err(tr("This is your own build. It never replaces itself.").into())));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_of_the_files() {
        let exe = Path::new(r"C:\Some.folder\smooth.exe");
        assert_eq!(new(exe), Path::new(r"C:\Some.folder\smooth.new.exe"));
        assert_eq!(old(exe).with_extension("").with_extension("exe"), exe);
    }
}

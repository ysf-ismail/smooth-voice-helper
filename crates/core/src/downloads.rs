//! What is on its way into the downloads folder, told from names and sizes alone. No file is ever opened. No Windows
//! code.
use std::collections::{HashMap, HashSet};

/// What browsers put behind the name of a file that is not all there yet.
const HALF: [&str; 2] = [".crdownload", ".part"];
/// So long a half file may stay the same size and still count, in seconds. After that it is one that was left behind.
const STILL: u64 = 60;

fn whole(name: &str) -> Option<&str> {
    HALF.iter().find_map(|e| name.len().checked_sub(e.len()).filter(|n| *n > 0 && name.as_bytes()[*n..].eq_ignore_ascii_case(e.as_bytes())).map(|n| &name[..n]))
}

#[derive(Clone, Copy)]
struct Half {
    size: u64,
    grew: u64,
    /// Seen to arrive or to grow since the watch began.
    live: bool,
}

#[derive(Default)]
pub struct Folder {
    halves: HashMap<String, Half>,
    /// The other files, with their sizes.
    files: HashMap<String, u64>,
    begun: bool,
}

#[derive(Debug, Default, PartialEq)]
pub struct Seen {
    /// The files on their way: the name without the browser's ending, and how much is there.
    pub coming: Vec<(String, u64)>,
    /// One of those has just arrived whole.
    pub done: bool,
}

impl Folder {
    /// The folder as it is now. `now`: seconds on any clock that only goes forward.
    pub fn look(&mut self, list: &[(String, u64)], now: u64) -> Seen {
        let mut halves = HashMap::new();
        let mut files = HashMap::new();
        for (name, size) in list {
            if whole(name).is_none() {
                files.insert(name.clone(), *size);
                continue;
            }
            let h = match self.halves.get(name) {
                Some(h) if h.size == *size => Half { live: h.live && now.saturating_sub(h.grew) < STILL, ..*h },
                Some(_) => Half { size: *size, grew: now, live: true },
                None => Half { size: *size, grew: now, live: self.begun },
            };
            halves.insert(name.clone(), h);
        }
        // Arrived: a half file is gone, and a whole one at least as large is new or has changed. Chrome gives it a name
        // that cannot be told from the half one's, so the size has to do.
        let mut taken = HashSet::new();
        let done = self.halves.iter().filter(|(n, h)| h.live && !halves.contains_key(*n)).any(|(_, h)| {
            let found = files.iter().find(|(n, size)| **size >= h.size.max(1) && self.files.get(*n) != Some(*size) && !taken.contains(*n));
            found.map(|(n, _)| taken.insert(n.clone())).is_some()
        });
        (self.halves, self.files, self.begun) = (halves, files, true);
        let mut coming: Vec<(String, u64)> = self.halves.iter().filter(|h| h.1.live).filter_map(|(n, h)| Some((whole(n)?.to_string(), h.size))).collect();
        coming.sort();
        Seen { coming, done }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn list(v: &[(&str, u64)]) -> Vec<(String, u64)> {
        v.iter().map(|f| (f.0.to_string(), f.1)).collect()
    }

    #[test]
    fn a_download_is_seen_from_its_first_piece_to_the_whole_file() {
        let mut f = Folder::default();
        assert_eq!(f.look(&list(&[("old.zip", 5)]), 0), Seen::default());
        assert_eq!(f.look(&list(&[("old.zip", 5), ("Unconfirmed 1.crdownload", 10)]), 1).coming, list(&[("Unconfirmed 1", 10)]));
        assert_eq!(f.look(&list(&[("old.zip", 5), ("map.zip.CRDOWNLOAD", 30)]), 2).coming, list(&[("map.zip", 30)]));
        let end = f.look(&list(&[("old.zip", 5), ("map.zip", 40)]), 3);
        assert_eq!(end, Seen { coming: vec![], done: true });
    }
    #[test]
    fn one_that_was_stopped_is_not_done() {
        let mut f = Folder::default();
        f.look(&[], 0);
        f.look(&list(&[("a.crdownload", 100)]), 1);
        assert!(!f.look(&[], 2).done);
        // Nor does something else that lands meanwhile and is too small count.
        f.look(&list(&[("b.part", 100)]), 3);
        assert!(!f.look(&list(&[("note.txt", 3)]), 4).done);
    }
    #[test]
    fn what_was_left_behind_is_no_download() {
        let mut f = Folder::default();
        let left = list(&[("x.crdownload", 9)]);
        assert!(f.look(&left, 0).coming.is_empty());
        assert!(f.look(&left, 500).coming.is_empty());
        // Until it grows again.
        assert_eq!(f.look(&list(&[("x.crdownload", 12)]), 501).coming.len(), 1);
        assert_eq!(f.look(&list(&[("x.crdownload", 12)]), 530).coming.len(), 1);
        assert!(f.look(&list(&[("x.crdownload", 12)]), 600).coming.is_empty());
    }
    #[test]
    fn firefox_keeps_an_empty_file_of_the_same_name_meanwhile() {
        let mut f = Folder::default();
        f.look(&[], 0);
        assert_eq!(f.look(&list(&[("f.iso", 0), ("f.iso.part", 70)]), 1).coming.len(), 1);
        assert!(f.look(&list(&[("f.iso", 80)]), 2).done);
    }
}

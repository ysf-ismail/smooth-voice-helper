//! Which way a text is read.

/// Letters of Arabic, Hebrew and their neighbours.
pub fn is_rtl(c: char) -> bool {
    c.is_alphabetic() && matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}')
}
/// Is it read from right to left? The first letter decides, as everywhere else.
pub fn rtl(s: &str) -> bool {
    s.chars().find(|c| c.is_alphabetic()).is_some_and(is_rtl)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_first_letter_decides() {
        for t in ["سلام", "12: سلام world", "«أهلا» Claude", "שלום"] {
            assert!(rtl(t), "{t}");
        }
        for t in ["", "123", "Claude سلام", "żółw", "...", "😀"] {
            assert!(!rtl(t), "{t}");
        }
    }
}

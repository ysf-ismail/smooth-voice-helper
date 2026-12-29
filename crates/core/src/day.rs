//! The day as a line: how far it has gone, for the thin line that is left of the pill at the top.

/// The line stands for the day from 8:00 to midnight, in minutes after midnight.
pub const FROM: u16 = 8 * 60;
pub const TO: u16 = 24 * 60;

/// Where a time is on the line, from 0 to 1.
pub fn along(minute: u16) -> f32 {
    (minute.clamp(FROM, TO) - FROM) as f32 / (TO - FROM) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_line_goes_from_eight_to_midnight() {
        assert_eq!((along(0), along(16 * 60), along(TO)), (0.0, 0.5, 1.0));
    }
}

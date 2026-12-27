use std::fmt;
use std::time;

use crate::i18n::{self, DurationWords};

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

/// Wraps a [`time::Duration`] to display it as e.g. `1 day 23 hours 59 minutes`.
#[derive(Debug, Clone)]
pub struct Duration(time::Duration);

impl From<time::Duration> for Duration {
    fn from(duration: time::Duration) -> Self {
        Self(duration)
    }
}

impl Duration {
    pub fn in_words(&self, words: &DurationWords) -> String {
        let mut remaining = self.0.as_secs();

        if remaining < MINUTE {
            return words.less_than_a_minute.to_string();
        }

        let mut parts = Vec::new();

        for (secs, [singular, plural]) in
            [(DAY, words.day), (HOUR, words.hour), (MINUTE, words.minute)]
        {
            let units = remaining / secs;
            remaining %= secs;

            if units == 0 {
                continue;
            }

            let unit = if units == 1 { singular } else { plural };
            parts.push(format!("{units} {unit}"));
        }

        parts.join(" ")
    }
}

/// For the terminal, which is in English.
impl fmt::Display for Duration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.in_words(&i18n::ENGLISH.duration))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_durations_in_words() {
        let pp = |secs| Duration::from(time::Duration::from_secs(secs)).to_string();

        assert_eq!(pp(0), "less than a minute");
        assert_eq!(pp(MINUTE - 1), "less than a minute");
        assert_eq!(pp(30), "less than a minute");
        assert_eq!(pp(MINUTE), "1 minute");

        assert_eq!(pp(DAY / 2), "12 hours");
        assert_eq!(pp(DAY), "1 day");
        assert_eq!(pp(10 * DAY), "10 days");

        assert_eq!(pp(DAY + MINUTE - 1), "1 day");
        assert_eq!(pp(DAY + MINUTE), "1 day 1 minute");
        assert_eq!(pp(DAY - 1), "23 hours 59 minutes");

        assert_eq!(pp(2 * DAY - 1), "1 day 23 hours 59 minutes");
    }

    #[test]
    fn formats_durations_in_portuguese() {
        let pp = |secs| {
            Duration::from(time::Duration::from_secs(secs)).in_words(&i18n::PORTUGUESE.duration)
        };

        assert_eq!(pp(30), "menos de um minuto");
        assert_eq!(pp(8 * HOUR), "8 horas");
        assert_eq!(pp(DAY + HOUR + MINUTE), "1 dia 1 hora 1 minuto");
    }
}

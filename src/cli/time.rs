use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Serialize, Serializer};

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// A moment in whole seconds since 1970, in UTC. Its text is RFC 3339, such as
/// `2026-12-18T10:04:00Z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Time(i64);

impl Time {
    pub(super) const fn from_seconds(seconds: i64) -> Self {
        Self(seconds)
    }

    pub(super) fn now() -> Self {
        // A clock set before 1970 is wrong, and so would be anything told from it.
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        Self(since.map_or(0, |since| {
            i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
        }))
    }

    /// How long before `now` this was.
    pub(super) const fn ago(self, now: Self) -> Ago {
        Ago(now.0.saturating_sub(self.0))
    }
}

impl fmt::Display for Time {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (days, second) = (self.0.div_euclid(DAY), self.0.rem_euclid(DAY));
        let (year, month, day) = civil_date(days);
        write!(
            f,
            "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
            second / HOUR,
            second % HOUR / MINUTE,
            second % MINUTE
        )
    }
}

impl Serialize for Time {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// The year, month and day of a number of days since 1970-01-01, in the
/// Gregorian calendar. The method is Howard Hinnant's `civil_from_days`:
/// <https://howardhinnant.github.io/date_algorithms.html#civil_from_days>.
const fn civil_date(days: i64) -> (i64, i64, i64) {
    // The count starts on 0000-03-01, so that a leap day ends a year.
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    // From March.
    let month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month + 2) / 5 + 1;
    let (month, year) = if month < 10 {
        (month + 3, year_of_era + era * 400)
    } else {
        (month - 9, year_of_era + era * 400 + 1)
    };
    (year, month, day)
}

/// How long ago something was, in words such as `3 days ago`, to the minute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Ago(i64);

impl fmt::Display for Ago {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (count, unit) = if self.0 < MINUTE {
            return f.write_str("less than a minute ago");
        } else if self.0 < HOUR {
            (self.0 / MINUTE, "minute")
        } else if self.0 < DAY {
            (self.0 / HOUR, "hour")
        } else {
            (self.0 / DAY, "day")
        };
        let plural = if count == 1 { "" } else { "s" };
        write!(f, "{count} {unit}{plural} ago")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_written_in_rfc_3339() {
        for (seconds, text) in [
            (0, "1970-01-01T00:00:00Z"),
            (-1, "1969-12-31T23:59:59Z"),
            (951_868_799, "2000-02-29T23:59:59Z"),
            (1_797_588_240, "2026-12-18T10:04:00Z"),
            // 2100 is not a leap year.
            (4_107_542_400, "2100-03-01T00:00:00Z"),
        ] {
            assert_eq!(Time::from_seconds(seconds).to_string(), text);
        }
    }

    #[test]
    fn an_age_is_told_in_its_largest_unit() {
        let now = Time::from_seconds(10 * DAY);
        for (ago, text) in [
            (-HOUR, "less than a minute ago"),
            (59, "less than a minute ago"),
            (MINUTE, "1 minute ago"),
            (HOUR - 1, "59 minutes ago"),
            (2 * HOUR + 59 * MINUTE, "2 hours ago"),
            (3 * DAY + 23 * HOUR, "3 days ago"),
        ] {
            let then = Time::from_seconds(now.0 - ago);
            assert_eq!(then.ago(now).to_string(), text);
        }
    }
}

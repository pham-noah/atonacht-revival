//! Civil dates for the task layer: the `YYYY-MM-DD` strings tasks carry, their
//! arithmetic, and when a repeating task falls due next.
//!
//! A task's date is text in the file (`@due(2026-11-06)`), so this module is
//! string-in, string-out; nothing here reads the clock unless asked. The
//! calendar itself is `crate::time`, which already knows the civil-date
//! algorithms.

use crate::time::{civil_from_days, days_from_civil, days_in_month};

/// A proleptic Gregorian date, and a `YYYY-MM-DD` task attribute.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub struct Date {
    pub y: i64,
    pub m: u32,
    pub d: u32,
}

const DAY_KEYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
pub const DAY_NAMES: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
pub const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

impl Date {
    pub fn new(y: i64, m: u32, d: u32) -> Self {
        Self { y, m, d }
    }

    /// Strict `YYYY-MM-DD`, and a real day: `2026-02-30` is not a date.
    pub fn parse(s: &str) -> Option<Self> {
        let b = s.as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return None;
        }
        let num = |t: &str| {
            t.bytes()
                .all(|c| c.is_ascii_digit())
                .then(|| t.parse::<u32>().ok())
                .flatten()
        };
        let (y, m, d) = (num(&s[0..4])? as i64, num(&s[5..7])?, num(&s[8..10])?);
        ((1..=12).contains(&m) && d >= 1 && d <= days_in_month(y, m)).then_some(Self { y, m, d })
    }

    /// Local today.
    pub fn today() -> Self {
        let (y, m, d, _, _) = crate::time::civil(crate::time::now());
        Self { y, m, d }
    }

    pub fn days(self) -> i64 {
        days_from_civil(self.y, self.m, self.d)
    }

    pub fn from_days(days: i64) -> Self {
        let (y, m, d) = civil_from_days(days);
        Self { y, m, d }
    }

    pub fn add_days(self, n: i64) -> Self {
        Self::from_days(self.days() + n)
    }

    /// 0 = Monday … 6 = Sunday.
    pub fn weekday(self) -> u32 {
        (self.days() + 3).rem_euclid(7) as u32
    }

    pub fn weekday_key(self) -> &'static str {
        DAY_KEYS[self.weekday() as usize]
    }

    pub fn last_of_month(self) -> bool {
        self.d == days_in_month(self.y, self.m)
    }

    /// `n` months on, on `day` of the month (or the same day as `self`), clamped
    /// to the month's length — the 31st of January plus a month is the 28th of
    /// February, and the caller decides whether that means "the last day".
    pub fn add_months(self, n: i32, day: Option<u32>) -> Self {
        let mut i = (self.m as i32 - 1) + n;
        let mut y = self.y;
        while i < 0 {
            i += 12;
            y -= 1;
        }
        while i > 11 {
            i -= 12;
            y += 1;
        }
        let m = i as u32 + 1;
        let d = (day.unwrap_or(self.d)).min(days_in_month(y, m));
        Self { y, m, d }
    }

    /// Next due date of a repeating task, counted from `self`.
    ///
    /// Rules: `daily` | `weekdays` | `weekly` | `weekly:thu` | `monthly` |
    /// `monthly:29` | `yearly`. `None` for a rule this does not know, so a
    /// typo leaves the task alone instead of inventing a date.
    pub fn next_occurrence(self, rule: &str) -> Option<Self> {
        let rule = rule.trim().to_lowercase();
        let (kind, arg) = rule.split_once(':').unwrap_or((rule.as_str(), ""));
        Some(match kind {
            "daily" => self.add_days(1),
            "weekdays" => {
                let mut n = self.add_days(1);
                while matches!(n.weekday_key(), "sat" | "sun") {
                    n = n.add_days(1);
                }
                n
            }
            "weekly" => {
                if arg.is_empty() {
                    return Some(self.add_days(7));
                }
                let want = DAY_KEYS
                    .iter()
                    .position(|k| *k == &arg[..arg.len().min(3)])?
                    as i64;
                let mut n = self.add_days(1);
                while n.weekday() as i64 != want {
                    n = n.add_days(1);
                }
                n
            }
            "monthly" if !arg.is_empty() => {
                let day = arg.parse::<u32>().ok().filter(|d| (1..=31).contains(d))?;
                self.add_months(1, Some(day))
            }
            "monthly" => {
                // `@repeat(monthly)` keeps the day of the month, but a task due on
                // the 31st would clamp to the 28th in February and then stay on the
                // 28th for good; a due date on the last day of its month therefore
                // means "the end of every month".
                let next = self.add_months(1, Some(1));
                if self.last_of_month() {
                    Self {
                        y: next.y,
                        m: next.m,
                        d: days_in_month(next.y, next.m),
                    }
                } else {
                    self.add_months(1, None)
                }
            }
            "yearly" => self.add_months(12, None),
            _ => return None,
        })
    }

    /// "Thursday, 29 October"
    pub fn long(self) -> String {
        format!(
            "{}, {} {}",
            DAY_NAMES[self.weekday() as usize],
            self.d,
            MONTHS[self.m as usize - 1]
        )
    }

    /// "Thu, 5 Nov"
    pub fn short_long(self) -> String {
        format!(
            "{}, {} {}",
            &DAY_NAMES[self.weekday() as usize][..3],
            self.d,
            &MONTHS[self.m as usize - 1][..3]
        )
    }
}

impl std::fmt::Display for Date {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.y, self.m, self.d)
    }
}

/// Next occurrence of `rule` from the `YYYY-MM-DD` string `due`.
pub fn next_occurrence(due: &str, rule: &str) -> Option<String> {
    Date::parse(due)?
        .next_occurrence(rule)
        .map(|d| d.to_string())
}

#[cfg(test)]
mod tests {
    use super::{Date, next_occurrence};

    fn d(s: &str) -> Date {
        Date::parse(s).unwrap_or_else(|| panic!("{s} is not a date"))
    }

    #[test]
    fn only_real_days_are_dates() {
        assert_eq!(d("2026-11-06"), Date::new(2026, 11, 6));
        assert_eq!(d("2024-02-29"), Date::new(2024, 2, 29), "a leap day");
        for bad in [
            "2026-11-6",
            "2026-1-06",
            "26-11-06",
            "2026/11/06",
            "2023-02-29",
            "2026-02-30",
            "2026-13-01",
            "2026-00-10",
            "2026-11-00",
            "",
            " 2026-11-06",
            "2026-11-06 ",
            "2026-11-06T00:00",
            "２０２６-11-06",
        ] {
            assert_eq!(Date::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_date_is_its_own_calendar() {
        // The month-end, a leap day and a year-end: the three places days-from-civil
        // and days-in-month are easy to get wrong.
        assert_eq!(d("2026-11-06").weekday_key(), "fri");
        assert_eq!(d("2026-12-31").add_days(1), Date::new(2027, 1, 1));
        assert_eq!(d("2024-02-28").add_days(1), Date::new(2024, 2, 29));
        assert_eq!(d("2026-01-31").add_days(1), Date::new(2026, 2, 1));
        assert_eq!(d("2026-03-01").add_days(-1), Date::new(2026, 2, 28));
        assert!(d("2026-02-28").last_of_month() && !d("2026-02-27").last_of_month());
        assert!(
            d("2024-02-29").last_of_month(),
            "a leap February ends on the 29th"
        );
        // Round trip through days for a long swathe of the calendar.
        let mut day = d("1999-12-01");
        for _ in 0..1000 {
            assert_eq!(Date::from_days(day.days()), day, "{day}");
            day = day.add_days(1);
        }
    }

    #[test]
    fn months_clamp_to_the_month_they_land_in() {
        assert_eq!(d("2026-01-31").add_months(1, None), Date::new(2026, 2, 28));
        assert_eq!(d("2026-03-31").add_months(-1, None), Date::new(2026, 2, 28));
        assert_eq!(
            d("2026-01-31").add_months(1, Some(15)),
            Date::new(2026, 2, 15)
        );
        assert_eq!(d("2026-11-06").add_months(14, None), Date::new(2028, 1, 6));
        assert_eq!(
            d("2026-11-06").add_months(-11, None),
            Date::new(2025, 12, 6)
        );
    }

    #[test]
    fn the_rules_atonacht_documents() {
        // Every rule Atonacht writes, from a Friday.
        let due = "2026-11-06"; // a Friday
        for (rule, want) in [
            ("daily", "2026-11-07"),
            ("weekdays", "2026-11-09"), // over the weekend
            ("weekly", "2026-11-13"),
            ("weekly:fri", "2026-11-13"),
            ("weekly:thu", "2026-11-12"), // earlier in the week still means next week
            ("weekly:mon", "2026-11-09"),
            ("monthly", "2026-12-06"),
            ("monthly:1", "2026-12-01"), // the 1st of every month, whatever the due date
            ("yearly", "2027-11-06"),
        ] {
            assert_eq!(next_occurrence(due, rule).as_deref(), Some(want), "{rule}");
        }
        // Case and spaces in the rule are the user's, not the syntax's.
        assert_eq!(
            next_occurrence(due, " Weekly:Thu ").as_deref(),
            Some("2026-11-12")
        );
        // A rule nobody defined leaves the task alone rather than guessing.
        for bad in [
            "every other day",
            "monthly:99",
            "weekly:xxx",
            "",
            "fortnightly",
        ] {
            assert_eq!(next_occurrence(due, bad), None, "{bad}");
        }
    }

    #[test]
    fn the_end_of_the_month_stays_the_end_of_the_month() {
        // The reason `monthly` has a branch of its own: clamping the 31st to the
        // 28th in February would move a monthly task permanently.
        assert_eq!(
            next_occurrence("2026-01-31", "monthly").as_deref(),
            Some("2026-02-28")
        );
        assert_eq!(
            next_occurrence("2026-02-28", "monthly").as_deref(),
            Some("2026-03-31"),
            "back to the end"
        );
        assert_eq!(
            next_occurrence("2026-04-30", "monthly").as_deref(),
            Some("2026-05-31")
        );
        assert_eq!(
            next_occurrence("2024-02-29", "monthly").as_deref(),
            Some("2024-03-31")
        );
        // An ordinary date is not a month end and keeps its day.
        assert_eq!(
            next_occurrence("2026-01-15", "monthly").as_deref(),
            Some("2026-02-15")
        );
        assert_eq!(
            next_occurrence("2026-01-29", "monthly").as_deref(),
            Some("2026-02-28"),
            "clamped"
        );
    }

    #[test]
    fn a_yearly_task_on_a_leap_day_lands_on_the_28th() {
        assert_eq!(
            next_occurrence("2024-02-29", "yearly").as_deref(),
            Some("2025-02-28")
        );
    }

    #[test]
    fn weekday_rules_cross_saturday_and_sunday() {
        assert_eq!(
            next_occurrence("2026-11-06", "weekdays").as_deref(),
            Some("2026-11-09")
        );
        assert_eq!(
            next_occurrence("2026-11-07", "weekdays").as_deref(),
            Some("2026-11-09"),
            "from a Saturday"
        );
        assert_eq!(
            next_occurrence("2026-11-08", "weekdays").as_deref(),
            Some("2026-11-09"),
            "from a Sunday"
        );
        assert_eq!(
            next_occurrence("2026-11-09", "weekdays").as_deref(),
            Some("2026-11-10")
        );
    }

    #[test]
    fn display_is_the_attribute_syntax() {
        assert_eq!(Date::new(2026, 1, 5).to_string(), "2026-01-05");
        assert_eq!(d("2026-11-06").long(), "Friday, 6 November");
        assert_eq!(d("2026-11-06").short_long(), "Fri, 6 Nov");
    }
}

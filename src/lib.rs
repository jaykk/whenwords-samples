//! whenwords - A relative time formatting library
//!
//! This library provides functions for formatting timestamps and durations
//! into human-readable strings.

use chrono::{DateTime, Datelike, TimeZone, Utc, Weekday};
use lazy_static::lazy_static;
use regex::Regex;
use thiserror::Error;

/// Error type for whenwords operations
#[derive(Error, Debug, PartialEq)]
pub enum WhenwordsError {
    #[error("Invalid duration: {0}")]
    InvalidDuration(String),

    #[error("Negative duration not allowed")]
    NegativeDuration,

    #[error("Empty input")]
    EmptyInput,

    #[error("Parse error: {0}")]
    ParseError(String),
}

/// Result type for whenwords operations
pub type Result<T> = std::result::Result<T, WhenwordsError>;

/// Options for duration formatting
#[derive(Debug, Clone, Default)]
pub struct DurationOptions {
    /// Use compact format (e.g., "2h 30m" instead of "2 hours, 30 minutes")
    pub compact: bool,
    /// Maximum number of units to display
    pub max_units: Option<usize>,
}

// Time constants in seconds
const SECONDS_PER_MINUTE: i64 = 60;
const SECONDS_PER_HOUR: i64 = 3600;
const SECONDS_PER_DAY: i64 = 86400;
const SECONDS_PER_WEEK: i64 = 604800;
const SECONDS_PER_MONTH: i64 = 2592000; // 30 days
const SECONDS_PER_YEAR: i64 = 31536000; // 365 days

/// Convert a timestamp difference to a human-readable relative time string.
///
/// # Arguments
/// * `timestamp` - The target timestamp in Unix seconds
/// * `reference` - The reference timestamp in Unix seconds (typically "now")
///
/// # Returns
/// A string like "just now", "5 minutes ago", "in 2 hours", etc.
///
/// # Examples
/// ```
/// use whenwords::timeago;
///
/// let result = timeago(1704067170, 1704067200);
/// assert_eq!(result, "just now");
/// ```
pub fn timeago(timestamp: i64, reference: i64) -> String {
    let diff = reference - timestamp;

    if diff == 0 {
        return "just now".to_string();
    }

    let (abs_diff, is_future) = if diff < 0 {
        (-diff, true)
    } else {
        (diff, false)
    };

    // For times within 44 seconds (past or future), return "just now"
    if abs_diff <= 44 {
        return "just now".to_string();
    }

    let (value, unit) = calculate_time_unit(abs_diff);

    if is_future {
        format!("in {} {}", value, pluralize(unit, value))
    } else {
        format!("{} {} ago", value, pluralize(unit, value))
    }
}

fn calculate_time_unit(seconds: i64) -> (i64, &'static str) {
    // Thresholds based on the spec
    if seconds < 45 {
        return (seconds, "second"); // Won't be used due to "just now" handling
    }

    if seconds < 90 {
        return (1, "minute");
    }

    let minutes = (seconds as f64 / 60.0).round() as i64;
    if seconds < 45 * 60 {
        return (minutes, "minute");
    }

    if seconds < 90 * 60 {
        return (1, "hour");
    }

    let hours = (seconds as f64 / 3600.0).round() as i64;
    if seconds < 22 * 3600 {
        return (hours, "hour");
    }

    if seconds < 36 * 3600 {
        return (1, "day");
    }

    let days = (seconds as f64 / 86400.0).round() as i64;
    if seconds < 26 * 86400 {
        return (days, "day");
    }

    if seconds < 46 * 86400 {
        return (1, "month");
    }

    // Use floor for months to match spec behavior
    let months = (seconds / (30 * 86400)).max(2);
    if seconds < 320 * 86400 {
        return (months, "month");
    }

    if seconds < 548 * 86400 {
        return (1, "year");
    }

    let years = (seconds as f64 / (365.0 * 86400.0)).round() as i64;
    (years, "year")
}

fn pluralize(unit: &str, count: i64) -> String {
    if count == 1 {
        unit.to_string()
    } else {
        format!("{}s", unit)
    }
}

/// Format a duration in seconds to a human-readable string.
///
/// # Arguments
/// * `seconds` - The duration in seconds (must be non-negative)
/// * `options` - Optional formatting options
///
/// # Returns
/// A formatted duration string like "2 hours, 30 minutes" or "2h 30m"
///
/// # Examples
/// ```
/// use whenwords::{duration, DurationOptions};
///
/// let result = duration(9000, None).unwrap();
/// assert_eq!(result, "2 hours, 30 minutes");
///
/// let compact = duration(9000, Some(DurationOptions { compact: true, max_units: None })).unwrap();
/// assert_eq!(compact, "2h 30m");
/// ```
pub fn duration(seconds: i64, options: Option<DurationOptions>) -> Result<String> {
    if seconds < 0 {
        return Err(WhenwordsError::NegativeDuration);
    }

    let opts = options.unwrap_or_default();
    let mut remaining = seconds;
    let mut parts: Vec<(i64, &str, &str)> = Vec::new();

    // Calculate each unit
    let years = remaining / SECONDS_PER_YEAR;
    remaining %= SECONDS_PER_YEAR;

    let months = remaining / SECONDS_PER_MONTH;
    remaining %= SECONDS_PER_MONTH;

    let days = remaining / SECONDS_PER_DAY;
    remaining %= SECONDS_PER_DAY;

    let hours = remaining / SECONDS_PER_HOUR;
    remaining %= SECONDS_PER_HOUR;

    let minutes = remaining / SECONDS_PER_MINUTE;
    remaining %= SECONDS_PER_MINUTE;

    let secs = remaining;

    // Build parts list with (value, full_unit, compact_unit)
    if years > 0 {
        parts.push((years, "year", "y"));
    }
    if months > 0 {
        parts.push((months, "month", "mo"));
    }
    if days > 0 {
        parts.push((days, "day", "d"));
    }
    if hours > 0 {
        parts.push((hours, "hour", "h"));
    }
    if minutes > 0 {
        parts.push((minutes, "minute", "m"));
    }
    if secs > 0 || parts.is_empty() {
        parts.push((secs, "second", "s"));
    }

    // Apply max_units if specified
    if let Some(max) = opts.max_units {
        if max > 0 && parts.len() > max {
            parts.truncate(max);
        }
    }

    // Format based on compact option
    if opts.compact {
        Ok(parts
            .iter()
            .map(|(val, _, compact)| format!("{}{}", val, compact))
            .collect::<Vec<_>>()
            .join(" "))
    } else {
        Ok(parts
            .iter()
            .map(|(val, unit, _)| format!("{} {}", val, pluralize(unit, *val)))
            .collect::<Vec<_>>()
            .join(", "))
    }
}

lazy_static! {
    static ref DURATION_PATTERN: Regex = Regex::new(
        r"(?i)(-?)(\d+(?:\.\d+)?)\s*(years?|yrs?|months?|mos?|weeks?|wks?|days?|hours?|hrs?|minutes?|mins?|seconds?|secs?|min|sec|yr|wk|hr|mo|y|w|d|h|m|s)"
    ).unwrap();

    static ref COLON_PATTERN: Regex = Regex::new(
        r"^(\d+):(\d{1,2})(?::(\d{1,2}))?$"
    ).unwrap();
}

/// Parse a duration string into seconds.
///
/// # Arguments
/// * `input` - A duration string like "2h30m", "2 hours and 30 minutes", "2:30:00"
///
/// # Returns
/// The duration in seconds, or an error if parsing fails
///
/// # Examples
/// ```
/// use whenwords::parse_duration;
///
/// assert_eq!(parse_duration("2h30m").unwrap(), 9000);
/// assert_eq!(parse_duration("2 hours and 30 minutes").unwrap(), 9000);
/// assert_eq!(parse_duration("2:30:00").unwrap(), 9000);
/// ```
pub fn parse_duration(input: &str) -> Result<i64> {
    let trimmed = input.trim();

    if trimmed.is_empty() {
        return Err(WhenwordsError::EmptyInput);
    }

    // Check for negative values
    if trimmed.starts_with('-') {
        return Err(WhenwordsError::NegativeDuration);
    }

    // Try colon notation first (h:mm or h:mm:ss)
    if let Some(caps) = COLON_PATTERN.captures(trimmed) {
        let hours: i64 = caps.get(1).unwrap().as_str().parse().unwrap_or(0);
        let minutes: i64 = caps.get(2).unwrap().as_str().parse().unwrap_or(0);
        let seconds: i64 = caps
            .get(3)
            .map(|m| m.as_str().parse().unwrap_or(0))
            .unwrap_or(0);

        return Ok(hours * SECONDS_PER_HOUR + minutes * SECONDS_PER_MINUTE + seconds);
    }

    // Parse duration components
    let mut total_seconds: f64 = 0.0;
    let mut found_any = false;

    for caps in DURATION_PATTERN.captures_iter(trimmed) {
        let sign = caps.get(1).map(|m| m.as_str()).unwrap_or("");
        if sign == "-" {
            return Err(WhenwordsError::NegativeDuration);
        }

        let value: f64 = caps.get(2).unwrap().as_str().parse().unwrap_or(0.0);
        let unit = caps.get(3).unwrap().as_str().to_lowercase();

        let multiplier = match unit.as_str() {
            "year" | "years" | "yr" | "yrs" | "y" => SECONDS_PER_YEAR as f64,
            "month" | "months" | "mo" | "mos" => SECONDS_PER_MONTH as f64,
            "week" | "weeks" | "wk" | "wks" | "w" => SECONDS_PER_WEEK as f64,
            "day" | "days" | "d" => SECONDS_PER_DAY as f64,
            "hour" | "hours" | "hr" | "hrs" | "h" => SECONDS_PER_HOUR as f64,
            "minute" | "minutes" | "min" | "mins" | "m" => SECONDS_PER_MINUTE as f64,
            "second" | "seconds" | "sec" | "secs" | "s" => 1.0,
            _ => continue,
        };

        total_seconds += value * multiplier;
        found_any = true;
    }

    if !found_any {
        return Err(WhenwordsError::InvalidDuration(format!(
            "Could not parse: {}",
            input
        )));
    }

    Ok(total_seconds.round() as i64)
}

/// Format a timestamp as a human-readable date relative to a reference date.
///
/// # Arguments
/// * `timestamp` - The target timestamp in Unix seconds
/// * `reference` - The reference timestamp in Unix seconds
///
/// # Returns
/// A string like "Today", "Yesterday", "Last Friday", "March 15", etc.
///
/// # Examples
/// ```
/// use whenwords::human_date;
///
/// // Same day returns "Today"
/// let result = human_date(1705276800, 1705276800);
/// assert_eq!(result, "Today");
/// ```
pub fn human_date(timestamp: i64, reference: i64) -> String {
    let target_dt = timestamp_to_utc(timestamp);
    let ref_dt = timestamp_to_utc(reference);

    let target_date = target_dt.date_naive();
    let ref_date = ref_dt.date_naive();

    let days_diff = (ref_date - target_date).num_days();

    match days_diff {
        0 => "Today".to_string(),
        1 => "Yesterday".to_string(),
        -1 => "Tomorrow".to_string(),
        2..=6 => {
            // Last [weekday] for past week
            let weekday = target_dt.weekday();
            format!("Last {}", weekday_name(weekday))
        }
        -6..=-2 => {
            // This [weekday] for upcoming week
            let weekday = target_dt.weekday();
            format!("This {}", weekday_name(weekday))
        }
        _ => {
            // Fall back to date format
            format_date(target_dt, ref_dt)
        }
    }
}

fn timestamp_to_utc(timestamp: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(timestamp, 0).unwrap_or_else(|| Utc.timestamp_opt(0, 0).unwrap())
}

fn weekday_name(weekday: Weekday) -> &'static str {
    match weekday {
        Weekday::Mon => "Monday",
        Weekday::Tue => "Tuesday",
        Weekday::Wed => "Wednesday",
        Weekday::Thu => "Thursday",
        Weekday::Fri => "Friday",
        Weekday::Sat => "Saturday",
        Weekday::Sun => "Sunday",
    }
}

fn month_name(month: u32) -> &'static str {
    match month {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "Unknown",
    }
}

fn format_date(target: DateTime<Utc>, reference: DateTime<Utc>) -> String {
    let month = month_name(target.month());
    let day = target.day();

    if target.year() != reference.year() {
        format!("{} {}, {}", month, day, target.year())
    } else {
        format!("{} {}", month, day)
    }
}

/// Format a date range as a human-readable string.
///
/// # Arguments
/// * `start` - The start timestamp in Unix seconds
/// * `end` - The end timestamp in Unix seconds
///
/// # Returns
/// A formatted range string like "January 15-22, 2024" or "January 15 - February 1, 2024"
///
/// # Examples
/// ```
/// use whenwords::date_range;
///
/// // Same day
/// let result = date_range(1705276800, 1705276800);
/// assert_eq!(result, "January 15, 2024");
///
/// // Same month range
/// let result = date_range(1705276800, 1705881600);
/// assert_eq!(result, "January 15\u{2013}22, 2024");
/// ```
pub fn date_range(start: i64, end: i64) -> String {
    // Auto-correct swapped inputs
    let (start, end) = if start > end {
        (end, start)
    } else {
        (start, end)
    };

    let start_dt = timestamp_to_utc(start);
    let end_dt = timestamp_to_utc(end);

    let start_date = start_dt.date_naive();
    let end_date = end_dt.date_naive();

    // Same day
    if start_date == end_date {
        return format!(
            "{} {}, {}",
            month_name(start_dt.month()),
            start_dt.day(),
            start_dt.year()
        );
    }

    // Same month and year
    if start_dt.year() == end_dt.year() && start_dt.month() == end_dt.month() {
        return format!(
            "{} {}\u{2013}{}, {}",
            month_name(start_dt.month()),
            start_dt.day(),
            end_dt.day(),
            start_dt.year()
        );
    }

    // Same year, different months
    if start_dt.year() == end_dt.year() {
        return format!(
            "{} {} \u{2013} {} {}, {}",
            month_name(start_dt.month()),
            start_dt.day(),
            month_name(end_dt.month()),
            end_dt.day(),
            start_dt.year()
        );
    }

    // Different years
    format!(
        "{} {}, {} \u{2013} {} {}, {}",
        month_name(start_dt.month()),
        start_dt.day(),
        start_dt.year(),
        month_name(end_dt.month()),
        end_dt.day(),
        end_dt.year()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    // ==================== TIMEAGO TESTS ====================

    mod timeago_tests {
        use super::*;

        // Reference timestamp: 2024-01-01 00:00:00 UTC = 1704067200
        const REF: i64 = 1704067200;

        #[test]
        fn test_just_now_identical() {
            assert_eq!(timeago(REF, REF), "just now");
        }

        #[test]
        fn test_just_now_30_seconds() {
            assert_eq!(timeago(REF - 30, REF), "just now");
        }

        #[test]
        fn test_just_now_44_seconds() {
            assert_eq!(timeago(REF - 44, REF), "just now");
        }

        #[test]
        fn test_1_minute_ago_45_seconds() {
            assert_eq!(timeago(REF - 45, REF), "1 minute ago");
        }

        #[test]
        fn test_1_minute_ago_89_seconds() {
            assert_eq!(timeago(REF - 89, REF), "1 minute ago");
        }

        #[test]
        fn test_2_minutes_ago_90_seconds() {
            assert_eq!(timeago(REF - 90, REF), "2 minutes ago");
        }

        #[test]
        fn test_30_minutes_ago() {
            assert_eq!(timeago(REF - 30 * 60, REF), "30 minutes ago");
        }

        #[test]
        fn test_44_minutes_ago() {
            assert_eq!(timeago(REF - 44 * 60, REF), "44 minutes ago");
        }

        #[test]
        fn test_1_hour_ago_45_minutes() {
            assert_eq!(timeago(REF - 45 * 60, REF), "1 hour ago");
        }

        #[test]
        fn test_1_hour_ago_89_minutes() {
            assert_eq!(timeago(REF - 89 * 60, REF), "1 hour ago");
        }

        #[test]
        fn test_2_hours_ago_90_minutes() {
            assert_eq!(timeago(REF - 90 * 60, REF), "2 hours ago");
        }

        #[test]
        fn test_5_hours_ago() {
            assert_eq!(timeago(REF - 5 * 3600, REF), "5 hours ago");
        }

        #[test]
        fn test_21_hours_ago() {
            assert_eq!(timeago(REF - 21 * 3600, REF), "21 hours ago");
        }

        #[test]
        fn test_1_day_ago_22_hours() {
            assert_eq!(timeago(REF - 22 * 3600, REF), "1 day ago");
        }

        #[test]
        fn test_1_day_ago_35_hours() {
            assert_eq!(timeago(REF - 35 * 3600, REF), "1 day ago");
        }

        #[test]
        fn test_2_days_ago_36_hours() {
            assert_eq!(timeago(REF - 36 * 3600, REF), "2 days ago");
        }

        #[test]
        fn test_7_days_ago() {
            assert_eq!(timeago(REF - 7 * 86400, REF), "7 days ago");
        }

        #[test]
        fn test_25_days_ago() {
            assert_eq!(timeago(REF - 25 * 86400, REF), "25 days ago");
        }

        #[test]
        fn test_1_month_ago_26_days() {
            assert_eq!(timeago(REF - 26 * 86400, REF), "1 month ago");
        }

        #[test]
        fn test_1_month_ago_45_days() {
            assert_eq!(timeago(REF - 45 * 86400, REF), "1 month ago");
        }

        #[test]
        fn test_2_months_ago_46_days() {
            assert_eq!(timeago(REF - 46 * 86400, REF), "2 months ago");
        }

        #[test]
        fn test_6_months_ago() {
            assert_eq!(timeago(REF - 184 * 86400, REF), "6 months ago");
        }

        #[test]
        fn test_10_months_ago() {
            assert_eq!(timeago(REF - 319 * 86400, REF), "10 months ago");
        }

        #[test]
        fn test_1_year_ago_320_days() {
            assert_eq!(timeago(REF - 320 * 86400, REF), "1 year ago");
        }

        #[test]
        fn test_1_year_ago_547_days() {
            assert_eq!(timeago(REF - 547 * 86400, REF), "1 year ago");
        }

        #[test]
        fn test_2_years_ago_548_days() {
            assert_eq!(timeago(REF - 548 * 86400, REF), "2 years ago");
        }

        #[test]
        fn test_5_years_ago() {
            assert_eq!(timeago(1546300800, REF), "5 years ago");
        }

        // Future tests
        #[test]
        fn test_future_just_now_30_seconds() {
            assert_eq!(timeago(REF + 30, REF), "just now");
        }

        #[test]
        fn test_future_in_1_minute() {
            assert_eq!(timeago(REF + 60, REF), "in 1 minute");
        }

        #[test]
        fn test_future_in_5_minutes() {
            assert_eq!(timeago(REF + 300, REF), "in 5 minutes");
        }

        #[test]
        fn test_future_in_1_hour() {
            assert_eq!(timeago(REF + 50 * 60, REF), "in 1 hour");
        }

        #[test]
        fn test_future_in_3_hours() {
            assert_eq!(timeago(REF + 3 * 3600, REF), "in 3 hours");
        }

        #[test]
        fn test_future_in_1_day() {
            assert_eq!(timeago(REF + 23 * 3600, REF), "in 1 day");
        }

        #[test]
        fn test_future_in_2_days() {
            assert_eq!(timeago(REF + 48 * 3600, REF), "in 2 days");
        }

        #[test]
        fn test_future_in_1_month() {
            assert_eq!(timeago(REF + 31 * 86400, REF), "in 1 month");
        }

        #[test]
        fn test_future_in_1_year() {
            assert_eq!(timeago(REF + 366 * 86400, REF), "in 1 year");
        }
    }

    // ==================== DURATION TESTS ====================

    mod duration_tests {
        use super::*;

        #[test]
        fn test_zero_seconds() {
            assert_eq!(duration(0, None).unwrap(), "0 seconds");
        }

        #[test]
        fn test_1_second() {
            assert_eq!(duration(1, None).unwrap(), "1 second");
        }

        #[test]
        fn test_45_seconds() {
            assert_eq!(duration(45, None).unwrap(), "45 seconds");
        }

        #[test]
        fn test_1_minute() {
            assert_eq!(duration(60, None).unwrap(), "1 minute");
        }

        #[test]
        fn test_1_minute_30_seconds() {
            assert_eq!(duration(90, None).unwrap(), "1 minute, 30 seconds");
        }

        #[test]
        fn test_2_minutes() {
            assert_eq!(duration(120, None).unwrap(), "2 minutes");
        }

        #[test]
        fn test_1_hour() {
            assert_eq!(duration(3600, None).unwrap(), "1 hour");
        }

        #[test]
        fn test_1_hour_1_minute() {
            assert_eq!(duration(3661, None).unwrap(), "1 hour, 1 minute, 1 second");
        }

        #[test]
        fn test_1_hour_30_minutes() {
            assert_eq!(duration(5400, None).unwrap(), "1 hour, 30 minutes");
        }

        #[test]
        fn test_2_hours_30_minutes() {
            assert_eq!(duration(9000, None).unwrap(), "2 hours, 30 minutes");
        }

        #[test]
        fn test_1_day() {
            assert_eq!(duration(86400, None).unwrap(), "1 day");
        }

        #[test]
        fn test_1_day_2_hours() {
            assert_eq!(duration(93600, None).unwrap(), "1 day, 2 hours");
        }

        #[test]
        fn test_7_days() {
            assert_eq!(duration(604800, None).unwrap(), "7 days");
        }

        #[test]
        fn test_1_month() {
            assert_eq!(duration(2592000, None).unwrap(), "1 month");
        }

        #[test]
        fn test_1_year() {
            assert_eq!(duration(31536000, None).unwrap(), "1 year");
        }

        #[test]
        fn test_1_year_2_months() {
            assert_eq!(duration(36720000, None).unwrap(), "1 year, 2 months");
        }

        // Compact tests
        #[test]
        fn test_compact_1h_1m() {
            let opts = DurationOptions {
                compact: true,
                max_units: None,
            };
            assert_eq!(duration(3661, Some(opts)).unwrap(), "1h 1m 1s");
        }

        #[test]
        fn test_compact_2h_30m() {
            let opts = DurationOptions {
                compact: true,
                max_units: None,
            };
            assert_eq!(duration(9000, Some(opts)).unwrap(), "2h 30m");
        }

        #[test]
        fn test_compact_1d_2h() {
            let opts = DurationOptions {
                compact: true,
                max_units: None,
            };
            assert_eq!(duration(93600, Some(opts)).unwrap(), "1d 2h");
        }

        #[test]
        fn test_compact_45s() {
            let opts = DurationOptions {
                compact: true,
                max_units: None,
            };
            assert_eq!(duration(45, Some(opts)).unwrap(), "45s");
        }

        #[test]
        fn test_compact_0s() {
            let opts = DurationOptions {
                compact: true,
                max_units: None,
            };
            assert_eq!(duration(0, Some(opts)).unwrap(), "0s");
        }

        // max_units tests
        #[test]
        fn test_max_units_1_hours() {
            let opts = DurationOptions {
                compact: false,
                max_units: Some(1),
            };
            assert_eq!(duration(3661, Some(opts)).unwrap(), "1 hour");
        }

        #[test]
        fn test_max_units_1_days() {
            let opts = DurationOptions {
                compact: false,
                max_units: Some(1),
            };
            assert_eq!(duration(93600, Some(opts)).unwrap(), "1 day");
        }

        #[test]
        fn test_max_units_3() {
            let opts = DurationOptions {
                compact: false,
                max_units: Some(3),
            };
            assert_eq!(
                duration(93661, Some(opts)).unwrap(),
                "1 day, 2 hours, 1 minute"
            );
        }

        #[test]
        fn test_compact_max_units_1() {
            let opts = DurationOptions {
                compact: true,
                max_units: Some(1),
            };
            assert_eq!(duration(9000, Some(opts)).unwrap(), "2h");
        }

        #[test]
        fn test_negative_error() {
            assert!(matches!(
                duration(-100, None),
                Err(WhenwordsError::NegativeDuration)
            ));
        }
    }

    // ==================== PARSE_DURATION TESTS ====================

    mod parse_duration_tests {
        use super::*;

        #[test]
        fn test_compact_hours_minutes() {
            assert_eq!(parse_duration("2h30m").unwrap(), 9000);
        }

        #[test]
        fn test_compact_with_space() {
            assert_eq!(parse_duration("2h 30m").unwrap(), 9000);
        }

        #[test]
        fn test_compact_with_comma() {
            assert_eq!(parse_duration("2h, 30m").unwrap(), 9000);
        }

        #[test]
        fn test_verbose() {
            assert_eq!(parse_duration("2 hours 30 minutes").unwrap(), 9000);
        }

        #[test]
        fn test_verbose_with_and() {
            assert_eq!(parse_duration("2 hours and 30 minutes").unwrap(), 9000);
        }

        #[test]
        fn test_verbose_with_comma_and() {
            assert_eq!(parse_duration("2 hours, and 30 minutes").unwrap(), 9000);
        }

        #[test]
        fn test_decimal_hours() {
            assert_eq!(parse_duration("2.5 hours").unwrap(), 9000);
        }

        #[test]
        fn test_decimal_compact() {
            assert_eq!(parse_duration("1.5h").unwrap(), 5400);
        }

        #[test]
        fn test_single_unit_minutes_verbose() {
            assert_eq!(parse_duration("90 minutes").unwrap(), 5400);
        }

        #[test]
        fn test_single_unit_minutes_compact() {
            assert_eq!(parse_duration("90m").unwrap(), 5400);
        }

        #[test]
        fn test_single_unit_min() {
            assert_eq!(parse_duration("90min").unwrap(), 5400);
        }

        #[test]
        fn test_colon_h_mm() {
            assert_eq!(parse_duration("2:30").unwrap(), 9000);
        }

        #[test]
        fn test_colon_h_mm_ss() {
            assert_eq!(parse_duration("1:30:00").unwrap(), 5400);
        }

        #[test]
        fn test_colon_with_seconds() {
            assert_eq!(parse_duration("0:05:30").unwrap(), 330);
        }

        #[test]
        fn test_days_verbose() {
            assert_eq!(parse_duration("2 days").unwrap(), 172800);
        }

        #[test]
        fn test_days_compact() {
            assert_eq!(parse_duration("2d").unwrap(), 172800);
        }

        #[test]
        fn test_weeks_verbose() {
            assert_eq!(parse_duration("1 week").unwrap(), 604800);
        }

        #[test]
        fn test_weeks_compact() {
            assert_eq!(parse_duration("1w").unwrap(), 604800);
        }

        #[test]
        fn test_mixed_verbose() {
            assert_eq!(
                parse_duration("1 day, 2 hours, and 30 minutes").unwrap(),
                95400
            );
        }

        #[test]
        fn test_mixed_compact() {
            assert_eq!(parse_duration("1d 2h 30m").unwrap(), 95400);
        }

        #[test]
        fn test_seconds_verbose() {
            assert_eq!(parse_duration("45 seconds").unwrap(), 45);
        }

        #[test]
        fn test_seconds_compact_s() {
            assert_eq!(parse_duration("45s").unwrap(), 45);
        }

        #[test]
        fn test_seconds_compact_sec() {
            assert_eq!(parse_duration("45sec").unwrap(), 45);
        }

        #[test]
        fn test_hours_hr() {
            assert_eq!(parse_duration("2hr").unwrap(), 7200);
        }

        #[test]
        fn test_hours_hrs() {
            assert_eq!(parse_duration("2hrs").unwrap(), 7200);
        }

        #[test]
        fn test_minutes_mins() {
            assert_eq!(parse_duration("30mins").unwrap(), 1800);
        }

        #[test]
        fn test_case_insensitive() {
            assert_eq!(parse_duration("2H 30M").unwrap(), 9000);
        }

        #[test]
        fn test_whitespace_tolerance() {
            assert_eq!(parse_duration("  2 hours   30 minutes  ").unwrap(), 9000);
        }

        #[test]
        fn test_error_empty() {
            assert!(matches!(
                parse_duration(""),
                Err(WhenwordsError::EmptyInput)
            ));
        }

        #[test]
        fn test_error_no_units() {
            assert!(matches!(
                parse_duration("hello world"),
                Err(WhenwordsError::InvalidDuration(_))
            ));
        }

        #[test]
        fn test_error_negative() {
            assert!(matches!(
                parse_duration("-5 hours"),
                Err(WhenwordsError::NegativeDuration)
            ));
        }

        #[test]
        fn test_error_just_number() {
            assert!(matches!(
                parse_duration("42"),
                Err(WhenwordsError::InvalidDuration(_))
            ));
        }
    }

    // ==================== HUMAN_DATE TESTS ====================

    mod human_date_tests {
        use super::*;

        // Reference: 2024-01-15 00:00:00 UTC (Monday) = 1705276800
        const REF: i64 = 1705276800;

        #[test]
        fn test_today() {
            assert_eq!(human_date(REF, REF), "Today");
        }

        #[test]
        fn test_today_same_day_different_time() {
            assert_eq!(human_date(REF + 12 * 3600, REF), "Today");
        }

        #[test]
        fn test_yesterday() {
            assert_eq!(human_date(REF - 86400, REF), "Yesterday");
        }

        #[test]
        fn test_tomorrow() {
            assert_eq!(human_date(REF + 86400, REF), "Tomorrow");
        }

        #[test]
        fn test_last_saturday() {
            // 2 days ago from Monday is Saturday
            assert_eq!(human_date(REF - 2 * 86400, REF), "Last Saturday");
        }

        #[test]
        fn test_last_friday() {
            // 3 days ago from Monday is Friday
            assert_eq!(human_date(REF - 3 * 86400, REF), "Last Friday");
        }

        #[test]
        fn test_last_thursday() {
            // 4 days ago from Monday is Thursday
            assert_eq!(human_date(REF - 4 * 86400, REF), "Last Thursday");
        }

        #[test]
        fn test_last_wednesday() {
            // 5 days ago from Monday is Wednesday
            assert_eq!(human_date(REF - 5 * 86400, REF), "Last Wednesday");
        }

        #[test]
        fn test_last_tuesday() {
            // 6 days ago from Monday is Tuesday
            assert_eq!(human_date(REF - 6 * 86400, REF), "Last Tuesday");
        }

        #[test]
        fn test_7_days_ago_becomes_date() {
            // 7 days ago becomes a date format
            let result = human_date(REF - 7 * 86400, REF);
            assert_eq!(result, "January 8");
        }

        #[test]
        fn test_this_wednesday() {
            // 2 days future from Monday is Wednesday
            assert_eq!(human_date(REF + 2 * 86400, REF), "This Wednesday");
        }

        #[test]
        fn test_this_thursday() {
            // 3 days future from Monday is Thursday
            assert_eq!(human_date(REF + 3 * 86400, REF), "This Thursday");
        }

        #[test]
        fn test_this_sunday() {
            // 6 days future from Monday is Sunday
            assert_eq!(human_date(REF + 6 * 86400, REF), "This Sunday");
        }

        #[test]
        fn test_7_days_future_becomes_date() {
            // 7 days future becomes a date format
            let result = human_date(REF + 7 * 86400, REF);
            assert_eq!(result, "January 22");
        }

        #[test]
        fn test_same_year_different_month() {
            // March 1, 2024
            assert_eq!(human_date(1709251200, REF), "March 1");
        }

        #[test]
        fn test_previous_year() {
            // January 1, 2023
            assert_eq!(human_date(1672531200, REF), "January 1, 2023");
        }

        #[test]
        fn test_next_year() {
            // January 6, 2025
            assert_eq!(human_date(1736121600, REF), "January 6, 2025");
        }
    }

    // ==================== DATE_RANGE TESTS ====================

    mod date_range_tests {
        use super::*;

        #[test]
        fn test_same_day() {
            assert_eq!(date_range(1705276800, 1705276800), "January 15, 2024");
        }

        #[test]
        fn test_same_day_different_times() {
            assert_eq!(date_range(1705276800, 1705320000), "January 15, 2024");
        }

        #[test]
        fn test_consecutive_days_same_month() {
            assert_eq!(
                date_range(1705276800, 1705363200),
                "January 15\u{2013}16, 2024"
            );
        }

        #[test]
        fn test_same_month_range() {
            assert_eq!(
                date_range(1705276800, 1705881600),
                "January 15\u{2013}22, 2024"
            );
        }

        #[test]
        fn test_same_year_different_months() {
            assert_eq!(
                date_range(1705276800, 1707955200),
                "January 15 \u{2013} February 15, 2024"
            );
        }

        #[test]
        fn test_different_years() {
            assert_eq!(
                date_range(1703721600, 1705276800),
                "December 28, 2023 \u{2013} January 15, 2024"
            );
        }

        #[test]
        fn test_full_year_span() {
            assert_eq!(
                date_range(1704067200, 1735603200),
                "January 1 \u{2013} December 31, 2024"
            );
        }

        #[test]
        fn test_swapped_inputs() {
            // Should auto-correct
            assert_eq!(
                date_range(1705881600, 1705276800),
                "January 15\u{2013}22, 2024"
            );
        }

        #[test]
        fn test_multi_year_span() {
            assert_eq!(
                date_range(1672531200, 1735689600),
                "January 1, 2023 \u{2013} January 1, 2025"
            );
        }
    }

    // ==================== MUTATION TESTING HELPERS ====================
    // These tests are designed to catch common mutations

    mod mutation_resistance_tests {
        use super::*;

        #[test]
        fn test_timeago_boundary_44_vs_45_seconds() {
            const REF: i64 = 1704067200;
            // 44 seconds should be "just now"
            assert_eq!(timeago(REF - 44, REF), "just now");
            // 45 seconds should be "1 minute ago"
            assert_eq!(timeago(REF - 45, REF), "1 minute ago");
        }

        #[test]
        fn test_timeago_boundary_89_vs_90_seconds() {
            const REF: i64 = 1704067200;
            assert_eq!(timeago(REF - 89, REF), "1 minute ago");
            assert_eq!(timeago(REF - 90, REF), "2 minutes ago");
        }

        #[test]
        fn test_pluralization_edge_cases() {
            assert_eq!(duration(1, None).unwrap(), "1 second");
            assert_eq!(duration(2, None).unwrap(), "2 seconds");
            assert_eq!(duration(0, None).unwrap(), "0 seconds");
        }

        #[test]
        fn test_parse_duration_returns_correct_values() {
            // Ensure specific values are correct, not off-by-one
            assert_eq!(parse_duration("1h").unwrap(), 3600);
            assert_eq!(parse_duration("1m").unwrap(), 60);
            assert_eq!(parse_duration("1s").unwrap(), 1);
            assert_ne!(parse_duration("1h").unwrap(), 3601);
            assert_ne!(parse_duration("1h").unwrap(), 3599);
        }

        #[test]
        fn test_date_range_en_dash_present() {
            let result = date_range(1705276800, 1705363200);
            assert!(result.contains('\u{2013}')); // en-dash
        }

        #[test]
        fn test_human_date_case_sensitivity() {
            const REF: i64 = 1705276800;
            let today = human_date(REF, REF);
            assert_eq!(today, "Today");
            assert_ne!(today, "today");
            assert_ne!(today, "TODAY");
        }

        #[test]
        fn test_duration_with_all_units() {
            // 1 year + 2 months + 3 days + 4 hours + 5 minutes + 6 seconds
            let secs = 31536000 + 2 * 2592000 + 3 * 86400 + 4 * 3600 + 5 * 60 + 6;
            let result = duration(secs, None).unwrap();
            assert!(result.contains("1 year"));
            assert!(result.contains("2 months"));
            assert!(result.contains("3 days"));
            assert!(result.contains("4 hours"));
            assert!(result.contains("5 minutes"));
            assert!(result.contains("6 seconds"));
        }

        #[test]
        fn test_colon_notation_edge_cases() {
            assert_eq!(parse_duration("0:00").unwrap(), 0);
            assert_eq!(parse_duration("0:01").unwrap(), 60);
            assert_eq!(parse_duration("1:00").unwrap(), 3600);
            assert_eq!(parse_duration("0:00:01").unwrap(), 1);
        }

        #[test]
        fn test_future_vs_past_distinction() {
            const REF: i64 = 1704067200;
            let past = timeago(REF - 3600, REF);
            let future = timeago(REF + 3600, REF);
            assert!(past.contains("ago"));
            assert!(future.contains("in "));
            assert!(!past.contains("in "));
            assert!(!future.contains("ago"));
        }

        #[test]
        fn test_date_range_order_correction() {
            // Swapped inputs should produce same result as correct order
            let normal = date_range(1705276800, 1705881600);
            let swapped = date_range(1705881600, 1705276800);
            assert_eq!(normal, swapped);
        }

        // Additional mutation-killing tests

        #[test]
        fn test_future_45_seconds_boundary() {
            const REF: i64 = 1704067200;
            // 44 seconds in future should be "just now"
            assert_eq!(timeago(REF + 44, REF), "just now");
            // 45 seconds in future should be "in 1 minute"
            assert_eq!(timeago(REF + 45, REF), "in 1 minute");
        }

        #[test]
        fn test_threshold_multiplication_checks() {
            const REF: i64 = 1704067200;
            // 89 minutes = 5340 seconds - should be "1 hour ago"
            assert_eq!(timeago(REF - 89 * 60, REF), "1 hour ago");
            // 35 hours - should be "1 day ago"
            assert_eq!(timeago(REF - 35 * 3600, REF), "1 day ago");
            // 45 days - should be "1 month ago"
            assert_eq!(timeago(REF - 45 * 86400, REF), "1 month ago");
            // 547 days - should be "1 year ago"
            assert_eq!(timeago(REF - 547 * 86400, REF), "1 year ago");
        }

        #[test]
        fn test_max_units_boundary() {
            // Test that max_units=0 doesn't truncate
            let opts_zero = DurationOptions {
                compact: false,
                max_units: Some(0),
            };
            let result = duration(3661, Some(opts_zero)).unwrap();
            assert!(result.contains("hour"));
            assert!(result.contains("minute"));
            assert!(result.contains("second"));

            // Test max_units=2 properly truncates 3 units
            let opts_two = DurationOptions {
                compact: false,
                max_units: Some(2),
            };
            let result = duration(3661, Some(opts_two)).unwrap();
            assert!(result.contains("hour"));
            assert!(result.contains("minute"));
            assert!(!result.contains("second"));
        }

        #[test]
        fn test_parse_duration_years_months() {
            // Test year parsing
            assert_eq!(parse_duration("1 year").unwrap(), 31536000);
            assert_eq!(parse_duration("2 years").unwrap(), 63072000);
            assert_eq!(parse_duration("1yr").unwrap(), 31536000);
            assert_eq!(parse_duration("1y").unwrap(), 31536000);

            // Test month parsing
            assert_eq!(parse_duration("1 month").unwrap(), 2592000);
            assert_eq!(parse_duration("2 months").unwrap(), 5184000);
            assert_eq!(parse_duration("1mo").unwrap(), 2592000);
        }

        #[test]
        fn test_all_month_names() {
            // Test all 12 months in date_range output
            let months = [
                (1704067200, "January"),    // Jan 1, 2024
                (1706745600, "February"),   // Feb 1, 2024
                (1709251200, "March"),      // Mar 1, 2024
                (1711929600, "April"),      // Apr 1, 2024
                (1714521600, "May"),        // May 1, 2024
                (1717200000, "June"),       // Jun 1, 2024
                (1719792000, "July"),       // Jul 1, 2024
                (1722470400, "August"),     // Aug 1, 2024
                (1725148800, "September"),  // Sep 1, 2024
                (1727740800, "October"),    // Oct 1, 2024
                (1730419200, "November"),   // Nov 1, 2024
                (1733011200, "December"),   // Dec 1, 2024
            ];

            for (ts, month_name) in months {
                let result = date_range(ts, ts);
                assert!(
                    result.contains(month_name),
                    "Expected '{}' to contain '{}'",
                    result,
                    month_name
                );
            }
        }

        #[test]
        fn test_date_range_equal_timestamps() {
            // Ensure equal timestamps don't trigger swap (start > end would be false, so no swap)
            let same_time = date_range(1705276800, 1705276800);
            assert_eq!(same_time, "January 15, 2024");

            // Ensure start < end works (no swap needed)
            let ordered = date_range(1705276800, 1705363200);
            assert!(ordered.contains("15"));
            assert!(ordered.contains("16"));
        }

        #[test]
        fn test_threshold_boundaries_for_mutations() {
            const REF: i64 = 1704067200;

            // Test around 90*60=5400 second threshold (1 hour boundary)
            // At 3 minutes (180 seconds), should still be minutes
            assert_eq!(timeago(REF - 180, REF), "3 minutes ago");
            // At 5399 seconds (just under 90 minutes), should be "1 hour ago"
            assert_eq!(timeago(REF - 5399, REF), "1 hour ago");

            // Test around 36*3600=129600 second threshold (1 day boundary)
            // At 2 hours (7200 seconds), should be hours
            assert_eq!(timeago(REF - 7200, REF), "2 hours ago");
            // At 35 hours (126000 seconds), should be "1 day ago"
            assert_eq!(timeago(REF - 126000, REF), "1 day ago");

            // Test around 548*86400 second threshold (1 year boundary)
            // At 365 days, should still be "1 year ago"
            assert_eq!(timeago(REF - 365 * 86400, REF), "1 year ago");
            // At 200 days, should be months, not years
            assert!(timeago(REF - 200 * 86400, REF).contains("months"));
        }

        #[test]
        fn test_duration_max_units_len_boundary() {
            // When parts.len() == max_units, should NOT truncate
            let opts = DurationOptions {
                compact: false,
                max_units: Some(2),
            };
            // 1 hour + 30 minutes = exactly 2 parts
            let result = duration(5400, Some(opts)).unwrap();
            assert_eq!(result, "1 hour, 30 minutes");
        }

        #[test]
        fn test_date_range_strict_inequality() {
            // Test that start > end (strictly greater) triggers swap
            // Start = Jan 20, End = Jan 15 -> should swap
            let result = date_range(1705708800, 1705276800);
            // After swap: Jan 15, Jan 20 -> "January 15-20, 2024"
            assert!(result.contains("15"));
            assert!(result.contains("20"));
        }

        #[test]
        fn test_multiplication_vs_addition_mutations() {
            const REF: i64 = 1704067200;

            // Test 50 seconds: should be "1 minute ago" (original 50 < 90*60=5400)
            // With mutation (90+60=150), still 50 < 150, so would pass
            // With mutation (90/60=1), 50 < 1 is false, would fail
            assert_eq!(timeago(REF - 50, REF), "1 minute ago");

            // Test 100 seconds: should be "2 minutes ago" (original 100 < 90*60=5400)
            // With mutation (90+60=150), 100 < 150 is true, would still work
            // With mutation (90/60=1), 100 < 1 is false, would fail
            assert_eq!(timeago(REF - 100, REF), "2 minutes ago");

            // Test at 151 seconds: should be "3 minutes ago" (original 151 < 5400)
            // With mutation (90+60=150), 151 < 150 is FALSE -> would wrongly go to hours check
            assert_eq!(timeago(REF - 151, REF), "3 minutes ago");
        }

        #[test]
        fn test_hour_day_multiplication_mutations() {
            const REF: i64 = 1704067200;

            // Test around 36*3600=129600 threshold (but specifically catching * -> +)
            // 36 + 3600 = 3636 seconds (about 1 hour)
            // 36 / 3600 = 0
            // Test at 4000 seconds: should be "1 hour ago" with original (4000 < 129600)
            // With +: 4000 < 3636 is FALSE, would fail
            assert_eq!(timeago(REF - 4000, REF), "1 hour ago");

            // Test around 548*86400 threshold for year
            // 548 + 86400 = 86948 seconds (about 1 day)
            // 548 / 86400 = 0
            // Test at 90000 seconds: should test year boundaries
            // At 320 days (27648000 seconds), should be "1 year ago"
            assert_eq!(timeago(REF - 27648000, REF), "1 year ago");
        }

        #[test]
        fn test_duration_parts_boundary() {
            // When parts.len() > max_units, truncate should happen
            // When parts.len() <= max_units, no truncation
            let opts3 = DurationOptions {
                compact: false,
                max_units: Some(3),
            };
            // 4 parts: 1d 2h 3m 4s = 93784 seconds
            let result = duration(93784, Some(opts3)).unwrap();
            // Should only have 3 parts: "1 day, 2 hours, 3 minutes"
            assert!(result.contains("day"));
            assert!(result.contains("hour"));
            assert!(result.contains("minute"));
            assert!(!result.contains("second"));

            // Now test exactly 3 parts - should keep all 3
            let opts3b = DurationOptions {
                compact: false,
                max_units: Some(3),
            };
            // 3 parts: 1d 2h 3m = 93780 seconds
            let result = duration(93780, Some(opts3b)).unwrap();
            assert_eq!(result, "1 day, 2 hours, 3 minutes");
        }
    }
}

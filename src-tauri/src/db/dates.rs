use chrono::{Duration, NaiveDate};

pub fn month_bounds(year: i32, month: u32) -> (NaiveDate, NaiveDate) {
    let start = NaiveDate::from_ymd_opt(year, month, 1).expect("valid month start");
    let end = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1).expect("valid next year") - Duration::days(1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1).expect("valid next month") - Duration::days(1)
    };
    (start, end)
}

pub fn in_range(day: NaiveDate, start: NaiveDate, end: NaiveDate) -> bool {
    day >= start && day <= end
}

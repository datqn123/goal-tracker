use chrono::{Datelike, Duration, Local, NaiveDate};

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

pub fn local_today() -> NaiveDate {
    Local::now().date_naive()
}

pub fn iso(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

pub fn week_start(today: NaiveDate) -> NaiveDate {
    let weekday = today.weekday().num_days_from_monday() as i64;
    today - Duration::days(weekday)
}

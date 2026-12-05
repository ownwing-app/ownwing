//! Public holidays, computed (no download): the national ones of a few countries, from fixed
//! dates, Easter, and "the nth weekday" rules. A country is added here with its strings.
use chrono::{Datelike, Duration, NaiveDate, Weekday};

use crate::lang::t;

pub const COUNTRIES: &[&str] = &["CA", "US", "GB", "FR", "DE", "ES", "IT", "MX"];

pub fn country_name(code: &str) -> String {
    match code {
        "CA" => t("calendar.country.ca", "Canada", &[]),
        "US" => t("calendar.country.us", "United States", &[]),
        "GB" => t("calendar.country.gb", "United Kingdom", &[]),
        "FR" => t("calendar.country.fr", "France", &[]),
        "DE" => t("calendar.country.de", "Germany", &[]),
        "ES" => t("calendar.country.es", "Spain", &[]),
        "IT" => t("calendar.country.it", "Italy", &[]),
        "MX" => t("calendar.country.mx", "Mexico", &[]),
        _ => code.to_string(),
    }
}

/// Easter Sunday (Gregorian, the anonymous algorithm).
pub fn easter(y: i32) -> NaiveDate {
    let a = y % 19;
    let b = y / 100;
    let c = y % 100;
    let d = b / 4;
    let e = b % 4;
    let f = (b + 8) / 25;
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - d - g + 15) % 30;
    let i = c / 4;
    let k = c % 4;
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let month = (h + l - 7 * m + 114) / 31;
    let day = (h + l - 7 * m + 114) % 31 + 1;
    NaiveDate::from_ymd_opt(y, month as u32, day as u32).unwrap()
}

/// The nth (1-based; -1 = last) weekday of a month.
fn nth(y: i32, m: u32, wd: Weekday, n: i32) -> NaiveDate {
    if n > 0 {
        let first = NaiveDate::from_ymd_opt(y, m, 1).unwrap();
        let off = (7 + wd.num_days_from_monday() as i64 - first.weekday().num_days_from_monday() as i64) % 7;
        first + Duration::days(off + 7 * (n as i64 - 1))
    } else {
        let next = if m == 12 { NaiveDate::from_ymd_opt(y + 1, 1, 1) } else { NaiveDate::from_ymd_opt(y, m + 1, 1) }.unwrap();
        let last = next - Duration::days(1);
        let off = (7 + last.weekday().num_days_from_monday() as i64 - wd.num_days_from_monday() as i64) % 7;
        last - Duration::days(off)
    }
}

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

/// The Monday on or before (Victoria Day: the Monday before May 25).
fn monday_before(x: NaiveDate) -> NaiveDate {
    x - Duration::days(x.weekday().num_days_from_monday() as i64)
}

pub fn holidays(country: &str, y: i32) -> Vec<(NaiveDate, String)> {
    let e = easter(y);
    let new_year = || (d(y, 1, 1), t("calendar.holiday.new_year", "New Year's Day", &[]));
    let christmas = || (d(y, 12, 25), t("calendar.holiday.christmas", "Christmas Day", &[]));
    let good_friday = || (e - Duration::days(2), t("calendar.holiday.good_friday", "Good Friday", &[]));
    let easter_monday = || (e + Duration::days(1), t("calendar.holiday.easter_monday", "Easter Monday", &[]));
    let labour = || (d(y, 5, 1), t("calendar.holiday.labour_day", "Labour Day", &[]));
    let mut v = match country {
        "CA" => vec![
            new_year(),
            good_friday(),
            (monday_before(d(y, 5, 24)), t("calendar.holiday.ca.victoria", "Victoria Day", &[])),
            (d(y, 7, 1), t("calendar.holiday.ca.canada_day", "Canada Day", &[])),
            (nth(y, 9, Weekday::Mon, 1), t("calendar.holiday.labour_day", "Labour Day", &[])),
            (d(y, 9, 30), t("calendar.holiday.ca.truth", "National Day for Truth and Reconciliation", &[])),
            (nth(y, 10, Weekday::Mon, 2), t("calendar.holiday.ca.thanksgiving", "Thanksgiving", &[])),
            (d(y, 11, 11), t("calendar.holiday.ca.remembrance", "Remembrance Day", &[])),
            christmas(),
            (d(y, 12, 26), t("calendar.holiday.boxing_day", "Boxing Day", &[])),
        ],
        "US" => vec![
            new_year(),
            (nth(y, 1, Weekday::Mon, 3), t("calendar.holiday.us.mlk", "Martin Luther King Jr. Day", &[])),
            (nth(y, 2, Weekday::Mon, 3), t("calendar.holiday.us.presidents", "Presidents' Day", &[])),
            (nth(y, 5, Weekday::Mon, -1), t("calendar.holiday.us.memorial", "Memorial Day", &[])),
            (d(y, 6, 19), t("calendar.holiday.us.juneteenth", "Juneteenth", &[])),
            (d(y, 7, 4), t("calendar.holiday.us.independence", "Independence Day", &[])),
            (nth(y, 9, Weekday::Mon, 1), t("calendar.holiday.us.labor_day", "Labor Day", &[])),
            (nth(y, 10, Weekday::Mon, 2), t("calendar.holiday.us.columbus", "Columbus Day", &[])),
            (d(y, 11, 11), t("calendar.holiday.us.veterans", "Veterans Day", &[])),
            (nth(y, 11, Weekday::Thu, 4), t("calendar.holiday.us.thanksgiving", "Thanksgiving", &[])),
            christmas(),
        ],
        "GB" => vec![
            new_year(),
            good_friday(),
            easter_monday(),
            (nth(y, 5, Weekday::Mon, 1), t("calendar.holiday.gb.early_may", "Early May bank holiday", &[])),
            (nth(y, 5, Weekday::Mon, -1), t("calendar.holiday.gb.spring", "Spring bank holiday", &[])),
            (nth(y, 8, Weekday::Mon, -1), t("calendar.holiday.gb.summer", "Summer bank holiday", &[])),
            christmas(),
            (d(y, 12, 26), t("calendar.holiday.boxing_day", "Boxing Day", &[])),
        ],
        "FR" => vec![
            new_year(),
            easter_monday(),
            (d(y, 5, 1), t("calendar.holiday.fr.labour", "Labour Day", &[])),
            (d(y, 5, 8), t("calendar.holiday.fr.victory", "Victory in Europe Day", &[])),
            (e + Duration::days(39), t("calendar.holiday.ascension", "Ascension Day", &[])),
            (e + Duration::days(50), t("calendar.holiday.whit_monday", "Whit Monday", &[])),
            (d(y, 7, 14), t("calendar.holiday.fr.bastille", "Bastille Day", &[])),
            (d(y, 8, 15), t("calendar.holiday.assumption", "Assumption Day", &[])),
            (d(y, 11, 1), t("calendar.holiday.all_saints", "All Saints' Day", &[])),
            (d(y, 11, 11), t("calendar.holiday.fr.armistice", "Armistice Day", &[])),
            christmas(),
        ],
        "DE" => vec![
            new_year(),
            good_friday(),
            easter_monday(),
            labour(),
            (e + Duration::days(39), t("calendar.holiday.ascension", "Ascension Day", &[])),
            (e + Duration::days(50), t("calendar.holiday.whit_monday", "Whit Monday", &[])),
            (d(y, 10, 3), t("calendar.holiday.de.unity", "German Unity Day", &[])),
            christmas(),
            (d(y, 12, 26), t("calendar.holiday.second_christmas", "Second Day of Christmas", &[])),
        ],
        "ES" => vec![
            new_year(),
            (d(y, 1, 6), t("calendar.holiday.epiphany", "Epiphany", &[])),
            good_friday(),
            labour(),
            (d(y, 8, 15), t("calendar.holiday.assumption", "Assumption Day", &[])),
            (d(y, 10, 12), t("calendar.holiday.es.national", "National Day of Spain", &[])),
            (d(y, 11, 1), t("calendar.holiday.all_saints", "All Saints' Day", &[])),
            (d(y, 12, 6), t("calendar.holiday.es.constitution", "Constitution Day", &[])),
            (d(y, 12, 8), t("calendar.holiday.immaculate", "Immaculate Conception", &[])),
            christmas(),
        ],
        "IT" => vec![
            new_year(),
            (d(y, 1, 6), t("calendar.holiday.epiphany", "Epiphany", &[])),
            easter_monday(),
            (d(y, 4, 25), t("calendar.holiday.it.liberation", "Liberation Day", &[])),
            labour(),
            (d(y, 6, 2), t("calendar.holiday.it.republic", "Republic Day", &[])),
            (d(y, 8, 15), t("calendar.holiday.assumption", "Assumption Day", &[])),
            (d(y, 11, 1), t("calendar.holiday.all_saints", "All Saints' Day", &[])),
            (d(y, 12, 8), t("calendar.holiday.immaculate", "Immaculate Conception", &[])),
            christmas(),
            (d(y, 12, 26), t("calendar.holiday.it.stephen", "St. Stephen's Day", &[])),
        ],
        "MX" => vec![
            new_year(),
            (nth(y, 2, Weekday::Mon, 1), t("calendar.holiday.mx.constitution", "Constitution Day", &[])),
            (nth(y, 3, Weekday::Mon, 3), t("calendar.holiday.mx.juarez", "Benito Juárez's Birthday", &[])),
            labour(),
            (d(y, 9, 16), t("calendar.holiday.mx.independence", "Independence Day", &[])),
            (nth(y, 11, Weekday::Mon, 3), t("calendar.holiday.mx.revolution", "Revolution Day", &[])),
            christmas(),
        ],
        _ => vec![],
    };
    v.sort_by_key(|(d, _)| *d);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_dates() {
        assert_eq!(easter(2026), d(2026, 4, 5));
        assert_eq!(easter(2027), d(2027, 3, 28));
        let ca = holidays("CA", 2026);
        assert!(ca.contains(&(d(2026, 5, 18), "Victoria Day".into())));
        assert!(ca.contains(&(d(2026, 10, 12), "Thanksgiving".into())));
        let us = holidays("US", 2026);
        assert!(us.contains(&(d(2026, 11, 26), "Thanksgiving".into())));
        assert!(us.contains(&(d(2026, 5, 25), "Memorial Day".into())));
        assert!(holidays("ZZ", 2026).is_empty());
        for c in COUNTRIES {
            assert!(!holidays(c, 2026).is_empty(), "{c}");
        }
    }
}

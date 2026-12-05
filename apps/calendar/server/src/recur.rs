//! Repeating events: RRULE (RFC 5545 § 3.3.10) expanded in the event's own time zone, so a 9:00
//! meeting stays at 9:00 across daylight saving. Covers what iOS, Android, Google and Outlook
//! write: FREQ, INTERVAL, COUNT, UNTIL, BYDAY (with ordinals), BYMONTHDAY, BYMONTH, BYSETPOS, WKST.
use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, TimeZone, Utc, Weekday};

use crate::ical::When;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub freq: Freq,
    pub interval: u32,
    pub count: Option<u32>,
    pub until: Option<When>,
    /// (ordinal, day): 0 = every such day in the period
    pub by_day: Vec<(i32, Weekday)>,
    pub by_month_day: Vec<i32>,
    pub by_month: Vec<u32>,
    pub by_set_pos: Vec<i32>,
    pub wkst: Weekday,
}

fn weekday(s: &str) -> Option<Weekday> {
    Some(match s {
        "MO" => Weekday::Mon,
        "TU" => Weekday::Tue,
        "WE" => Weekday::Wed,
        "TH" => Weekday::Thu,
        "FR" => Weekday::Fri,
        "SA" => Weekday::Sat,
        "SU" => Weekday::Sun,
        _ => return None,
    })
}

pub fn day_code(d: Weekday) -> &'static str {
    ["MO", "TU", "WE", "TH", "FR", "SA", "SU"][d.num_days_from_monday() as usize]
}

/// Parses `FREQ=WEEKLY;BYDAY=MO,WE` (an `RRULE:` prefix is allowed).
pub fn parse(s: &str) -> Option<Rule> {
    let s = s.trim().strip_prefix("RRULE:").unwrap_or(s.trim());
    let mut r = Rule { freq: Freq::Daily, interval: 1, count: None, until: None, by_day: vec![], by_month_day: vec![], by_month: vec![], by_set_pos: vec![], wkst: Weekday::Mon };
    let mut freq = None;
    for part in s.split(';').filter(|p| !p.is_empty()) {
        let (k, v) = part.split_once('=')?;
        let list = || v.split(',').filter(|x| !x.is_empty());
        match k.to_ascii_uppercase().as_str() {
            "FREQ" => {
                freq = Some(match v.to_ascii_uppercase().as_str() {
                    "DAILY" => Freq::Daily,
                    "WEEKLY" => Freq::Weekly,
                    "MONTHLY" => Freq::Monthly,
                    "YEARLY" => Freq::Yearly,
                    _ => return None, // HOURLY and below: not a calendar's
                })
            }
            "INTERVAL" => r.interval = v.parse().ok().filter(|n| *n >= 1)?,
            "COUNT" => r.count = Some(v.parse().ok()?),
            "UNTIL" => r.until = crate::ical::parse_when(v, None, None, None),
            "BYDAY" => {
                for d in list() {
                    let d = d.to_ascii_uppercase();
                    let (n, w) = d.split_at(d.len().saturating_sub(2));
                    r.by_day.push((if n.is_empty() || n == "+" { 0 } else { n.trim_start_matches('+').parse().ok()? }, weekday(w)?));
                }
            }
            "BYMONTHDAY" => r.by_month_day = list().map(|x| x.parse().ok()).collect::<Option<_>>()?,
            "BYMONTH" => r.by_month = list().map(|x| x.parse().ok()).collect::<Option<_>>()?,
            "BYSETPOS" => r.by_set_pos = list().map(|x| x.parse().ok()).collect::<Option<_>>()?,
            "WKST" => r.wkst = weekday(&v.to_ascii_uppercase())?,
            _ => {} // BYHOUR, BYMINUTE…: ignored (calendars don't write them)
        }
    }
    r.freq = freq?;
    Some(r)
}

fn days_in_month(y: i32, m: u32) -> u32 {
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    (NaiveDate::from_ymd_opt(ny, nm, 1).unwrap() - NaiveDate::from_ymd_opt(y, m, 1).unwrap()).num_days() as u32
}

/// The days of one month that BYMONTHDAY / BYDAY pick (sorted), or `default` when neither is set.
fn month_days(r: &Rule, y: i32, m: u32, default: u32) -> Vec<NaiveDate> {
    let n = days_in_month(y, m);
    let day = |d: u32| NaiveDate::from_ymd_opt(y, m, d);
    let from_md: Option<Vec<u32>> = (!r.by_month_day.is_empty()).then(|| r.by_month_day.iter().filter_map(|&d| if d > 0 && d as u32 <= n { Some(d as u32) } else if d < 0 && (-d) as u32 <= n { Some(n + 1 - (-d) as u32) } else { None }).collect());
    let from_bd: Option<Vec<u32>> = (!r.by_day.is_empty()).then(|| {
        let mut v = Vec::new();
        for &(ord, wd) in &r.by_day {
            let all: Vec<u32> = (1..=n).filter(|&d| day(d).unwrap().weekday() == wd).collect();
            match ord {
                0 => v.extend(all),
                o if o > 0 => v.extend(all.get(o as usize - 1)),
                o => v.extend(all.len().checked_sub((-o) as usize).and_then(|i| all.get(i))),
            }
        }
        v
    });
    let mut days: Vec<u32> = match (from_md, from_bd) {
        (Some(a), Some(b)) => a.into_iter().filter(|d| b.contains(d)).collect(),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => if default <= n { vec![default] } else { vec![] },
    };
    days.sort_unstable();
    days.dedup();
    days.into_iter().filter_map(day).collect()
}

fn set_pos(r: &Rule, v: Vec<NaiveDate>) -> Vec<NaiveDate> {
    if r.by_set_pos.is_empty() {
        return v;
    }
    let mut o: Vec<NaiveDate> = r.by_set_pos.iter().filter_map(|&p| if p > 0 { v.get(p as usize - 1).copied() } else { v.len().checked_sub((-p) as usize).and_then(|i| v.get(i).copied()) }).collect();
    o.sort_unstable();
    o.dedup();
    o
}

/// The dates one period (`k` intervals after the first) holds, in order.
fn period(r: &Rule, first: NaiveDate, k: i64) -> Vec<NaiveDate> {
    let step = r.interval as i64 * k;
    let month_ok = |d: &NaiveDate| r.by_month.is_empty() || r.by_month.contains(&d.month());
    match r.freq {
        Freq::Daily => {
            let d = first + Duration::days(step);
            let ok = month_ok(&d) && (r.by_day.is_empty() || r.by_day.iter().any(|(_, w)| *w == d.weekday())) && (r.by_month_day.is_empty() || month_days(&Rule { by_day: vec![], ..r.clone() }, d.year(), d.month(), 0).contains(&d));
            if ok { vec![d] } else { vec![] }
        }
        Freq::Weekly => {
            let back = (7 + first.weekday().num_days_from_monday() as i64 - r.wkst.num_days_from_monday() as i64) % 7;
            let week = first - Duration::days(back) + Duration::weeks(step);
            let wds: Vec<Weekday> = if r.by_day.is_empty() { vec![first.weekday()] } else { r.by_day.iter().map(|(_, w)| *w).collect() };
            let mut v: Vec<NaiveDate> = (0..7).map(|i| week + Duration::days(i)).filter(|d| wds.contains(&d.weekday()) && month_ok(d)).collect();
            v.sort_unstable();
            set_pos(r, v)
        }
        Freq::Monthly => {
            let idx = first.year() as i64 * 12 + first.month0() as i64 + step;
            let (y, m) = ((idx.div_euclid(12)) as i32, (idx.rem_euclid(12)) as u32 + 1);
            if !r.by_month.is_empty() && !r.by_month.contains(&m) {
                return vec![];
            }
            set_pos(r, month_days(r, y, m, first.day()))
        }
        Freq::Yearly => {
            let y = first.year() + step as i32;
            let months: Vec<u32> = if r.by_month.is_empty() { vec![first.month()] } else { r.by_month.clone() };
            let mut v = Vec::new();
            for m in months {
                v.extend(month_days(r, y, m, first.day()));
            }
            v.sort_unstable();
            set_pos(r, v)
        }
    }
}

fn at(d: NaiveDate, start: &When, time: NaiveTime) -> Option<When> {
    match start {
        When::Date(_) => Some(When::Date(d)),
        When::At(_, Some(tz)) => {
            let n = d.and_time(time);
            let l = tz.from_local_datetime(&n).earliest().or_else(|| tz.from_local_datetime(&(n + Duration::hours(1))).earliest())?;
            Some(When::At(l.with_timezone(&Utc), Some(*tz)))
        }
        When::At(_, None) => Some(When::At(Utc.from_utc_datetime(&d.and_time(time)), None)),
    }
}

/// The most occurrences one series gives (a rule with no end, read far ahead).
pub const MAX: usize = 5000;

/// The starts of a series' occurrences that begin before `to` and end after `from` (each lasts
/// `dur` seconds), the first being `start` itself. EXDATEs leave theirs out.
pub fn expand(start: &When, rule: Option<&Rule>, rdates: &[When], exdates: &[When], dur: i64, from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<When> {
    let overlaps = |w: &When| w.utc() < to && w.utc() + Duration::seconds(dur.max(1)) > from;
    let excluded = |w: &When| exdates.iter().any(|x| x.utc() == w.utc() || (x.is_date() && w.is_date() && x == w));
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut push = |w: When, out: &mut Vec<When>| {
        if seen.insert(w.utc()) && overlaps(&w) && !excluded(&w) {
            out.push(w);
        }
    };
    push(*start, &mut out);
    for r in rdates {
        push(*r, &mut out);
    }
    let Some(rule) = rule else {
        out.sort_by_key(When::utc);
        return out;
    };
    let (first, time) = match start {
        When::Date(d) => (*d, NaiveTime::MIN),
        When::At(t, Some(tz)) => {
            let l = t.with_timezone(tz);
            (l.date_naive(), l.time())
        }
        When::At(t, None) => (t.date_naive(), t.time()),
    };
    let mut n = 1u32; // the start counts as the first
    let mut k = 0i64;
    let mut empty_periods = 0;
    'periods: loop {
        let days = period(rule, first, k);
        k += 1;
        if days.is_empty() {
            empty_periods += 1;
            // a rule that never matches (BYMONTHDAY=31 in a 30-day-only BYMONTH) ends here
            if empty_periods > 2000 {
                break;
            }
            continue;
        }
        empty_periods = 0;
        for d in days {
            if d <= first {
                continue;
            }
            let Some(w) = at(d, start, time) else { continue };
            if let Some(u) = &rule.until {
                let past = match (u, &w) {
                    (When::Date(ud), _) => d > *ud,
                    (When::At(ut, _), _) => w.utc() > *ut,
                };
                if past {
                    break 'periods;
                }
            }
            if rule.count.is_some_and(|c| n >= c) || n as usize >= MAX * 4 {
                break 'periods;
            }
            n += 1;
            if w.utc() >= to {
                break 'periods;
            }
            push(w, &mut out);
            if out.len() >= MAX {
                break 'periods;
            }
        }
    }
    out.sort_by_key(When::utc);
    out
}

/// When a series ends (its last occurrence's end), or `None` when it goes on for ever.
pub fn series_end(start: &When, rule: Option<&Rule>, rdates: &[When], dur: i64) -> Option<DateTime<Utc>> {
    let last_rdate = rdates.iter().map(When::utc).max();
    let Some(r) = rule else {
        return Some(start.utc().max(last_rdate.unwrap_or(start.utc())) + Duration::seconds(dur));
    };
    if r.count.is_none() && r.until.is_none() {
        return None;
    }
    let far = Utc.with_ymd_and_hms(9999, 1, 1, 0, 0, 0).unwrap();
    let all = expand(start, Some(r), rdates, &[], dur, start.utc() - Duration::days(1), far);
    all.last().map(|w| w.utc() + Duration::seconds(dur))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ical::parse_when;

    fn utc(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }
    fn api(v: &[When]) -> Vec<String> {
        v.iter().map(When::api).collect()
    }

    #[test]
    fn weekly_keeps_local_time_across_daylight_saving() {
        let s = parse_when("20261026T090000", Some("America/Toronto"), None, None).unwrap();
        let r = parse("FREQ=WEEKLY;BYDAY=MO").unwrap();
        let v = expand(&s, Some(&r), &[], &[], 3600, utc("2026-10-20T00:00:00Z"), utc("2026-11-10T00:00:00Z"));
        // 9:00 EDT is 13:00Z; after Nov 1, 9:00 EST is 14:00Z
        assert_eq!(api(&v), ["2026-10-26T13:00:00Z", "2026-11-02T14:00:00Z", "2026-11-09T14:00:00Z"]);
    }

    #[test]
    fn count_until_interval_exdate() {
        let s = parse_when("20261201T100000Z", None, None, None).unwrap();
        let far = (utc("2026-01-01T00:00:00Z"), utc("2028-01-01T00:00:00Z"));
        let r = parse("FREQ=DAILY;COUNT=3").unwrap();
        assert_eq!(expand(&s, Some(&r), &[], &[], 60, far.0, far.1).len(), 3);
        let r = parse("FREQ=DAILY;INTERVAL=2;UNTIL=20261207T100000Z").unwrap();
        assert_eq!(api(&expand(&s, Some(&r), &[], &[], 60, far.0, far.1)), ["2026-12-01T10:00:00Z", "2026-12-03T10:00:00Z", "2026-12-05T10:00:00Z", "2026-12-07T10:00:00Z"]);
        let ex = parse_when("20261203T100000Z", None, None, None).unwrap();
        assert_eq!(expand(&s, Some(&r), &[], &[ex], 60, far.0, far.1).len(), 3);
        assert_eq!(series_end(&s, Some(&r), &[], 60), Some(utc("2026-12-07T10:01:00Z")));
        assert_eq!(series_end(&s, Some(&parse("FREQ=DAILY").unwrap()), &[], 60), None);
    }

    #[test]
    fn monthly_and_yearly_rules_phones_write() {
        let far = (utc("2026-01-01T00:00:00Z"), utc("2027-12-31T00:00:00Z"));
        // the last Friday of each month
        let s = parse_when("20261127", None, Some("DATE"), None).unwrap();
        let r = parse("FREQ=MONTHLY;BYDAY=-1FR;COUNT=3").unwrap();
        assert_eq!(api(&expand(&s, Some(&r), &[], &[], 86400, far.0, far.1)), ["2026-11-27", "2026-12-25", "2027-01-29"]);
        // the 31st: months without one are skipped
        let s = parse_when("20260131", None, Some("DATE"), None).unwrap();
        let r = parse("FREQ=MONTHLY;COUNT=3").unwrap();
        assert_eq!(api(&expand(&s, Some(&r), &[], &[], 86400, far.0, far.1)), ["2026-01-31", "2026-03-31", "2026-05-31"]);
        // the last weekday of the month (BYSETPOS)
        let s = parse_when("20260130", None, Some("DATE"), None).unwrap();
        let r = parse("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1;COUNT=3").unwrap();
        assert_eq!(api(&expand(&s, Some(&r), &[], &[], 86400, far.0, far.1)), ["2026-01-30", "2026-02-27", "2026-03-31"]);
        // Thanksgiving in the US
        let s = parse_when("20261126", None, Some("DATE"), None).unwrap();
        let r = parse("FREQ=YEARLY;BYMONTH=11;BYDAY=4TH").unwrap();
        assert_eq!(api(&expand(&s, Some(&r), &[], &[], 86400, far.0, far.1)), ["2026-11-26", "2027-11-25"]);
        // birthdays on Feb 29
        let s = parse_when("20240229", None, Some("DATE"), None).unwrap();
        let r = parse("FREQ=YEARLY").unwrap();
        assert_eq!(api(&expand(&s, Some(&r), &[], &[], 86400, utc("2024-01-01T00:00:00Z"), utc("2029-01-01T00:00:00Z"))), ["2024-02-29", "2028-02-29"]);
    }

    #[test]
    fn weekly_with_interval_and_wkst() {
        let s = parse_when("20261201T090000Z", None, None, None).unwrap(); // a Tuesday
        let r = parse("FREQ=WEEKLY;INTERVAL=2;BYDAY=TU,TH;COUNT=4").unwrap();
        let v = expand(&s, Some(&r), &[], &[], 60, utc("2026-01-01T00:00:00Z"), utc("2027-06-01T00:00:00Z"));
        assert_eq!(api(&v), ["2026-12-01T09:00:00Z", "2026-12-03T09:00:00Z", "2026-12-15T09:00:00Z", "2026-12-17T09:00:00Z"]);
    }

    #[test]
    fn a_window_far_ahead_is_quick() {
        let s = parse_when("20000101T090000Z", None, None, None).unwrap();
        let r = parse("FREQ=DAILY").unwrap();
        let v = expand(&s, Some(&r), &[], &[], 60, utc("2026-12-01T00:00:00Z"), utc("2026-12-08T00:00:00Z"));
        assert_eq!(v.len(), 7);
        assert!(parse("FREQ=HOURLY").is_none());
        assert!(parse("BYDAY=MO").is_none());
    }
}

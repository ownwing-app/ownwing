//! "When was this taken?" Ported from organize.py (agreed 2026-11-25): DateTimeOriginal > QuickTime
//! CreationDate > a date in the file name > CreateDate > the Camera Uploads YYYY/MM folder > mtime.
//! Times are local wall-clock, stored as seconds with the naive time read as UTC.
use crate::exif::Meta;
use regex::Regex;
use std::sync::LazyLock;
use time::{Date, Month, PrimitiveDateTime, Time};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Taken {
    pub at: i64,
    pub tz_offset: Option<i32>, // minutes east of UTC
    pub src: &'static str,
}

fn valid_date(y: i32, m: u8, d: u8) -> Option<Date> {
    if !(1990..=2100).contains(&y) {
        return None;
    }
    let date = Date::from_calendar_date(y, Month::try_from(m).ok()?, d).ok()?;
    let today = time::OffsetDateTime::now_utc().date();
    (date <= today.next_day()?).then_some(date)
}

fn secs(date: Date, h: u8, mi: u8, s: u8) -> Option<i64> {
    let t = Time::from_hms(h, mi, s).ok()?;
    Some(PrimitiveDateTime::new(date, t).assume_utc().unix_timestamp())
}

/// "2026:09:10 14:47:02", optionally followed by ".344" and "+02:00"/"-04:00"/"Z".
pub fn parse_exif(s: &str) -> Option<(i64, Option<i32>)> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(\d{4})[:-](\d{2})[:-](\d{2})[ T](\d{2}):(\d{2})(?::(\d{2}))?(?:\.\d+)?\s*(Z|[+-]\d{2}:?\d{2})?").unwrap()
    });
    let c = RE.captures(s.trim())?;
    let n = |i: usize| c.get(i).map(|m| m.as_str().parse::<i64>().unwrap_or(0)).unwrap_or(0);
    let date = valid_date(n(1) as i32, n(2) as u8, n(3) as u8)?;
    let at = secs(date, n(4) as u8, n(5) as u8, n(6) as u8)?;
    Some((at, c.get(7).and_then(|m| parse_offset(m.as_str()))))
}

pub fn parse_offset(s: &str) -> Option<i32> {
    let s = s.trim();
    if s == "Z" {
        return Some(0);
    }
    let sign = match s.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let digits: String = s[1..].chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() != 4 {
        return None;
    }
    let h: i32 = digits[..2].parse().ok()?;
    let m: i32 = digits[2..].parse().ok()?;
    (h <= 14 && m < 60).then_some(sign * (h * 60 + m))
}

/// Dates in file names: IMG_20230101_123456, PXL_20231202_154521637, 2021-05-04 10.11.12,
/// Screenshot_2022-03-01-10-11-12, Nextcloud iOS "26-09-10 14-47-02 0015", epoch milliseconds.
pub fn from_name(name: &str) -> Option<i64> {
    static FULL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?:^|[^\d])((?:19|20)\d{2})[-_.]?(\d{2})[-_.]?(\d{2})[-_ T.]{1,3}(\d{2})[-_.:h]?(\d{2})[-_.:m]?(\d{2})(?:[^\d]|\d{3}(?:[^\d]|$)|$)").unwrap()
    });
    static DAY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?:^|[^\d])((?:19|20)\d{2})[-_.]?(\d{2})[-_.]?(\d{2})(?:[^\d]|$)").unwrap()
    });
    static NCIOS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d{2})-(\d{2})-(\d{2}) (\d{2})-(\d{2})-(\d{2}) ").unwrap());
    static EPOCH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(1[3-7]\d{11})(?:[^\d]|$)").unwrap());

    let n = |c: &regex::Captures, i: usize| c[i].parse::<i64>().unwrap_or(-1);
    if let Some(c) = NCIOS.captures(name) {
        if let Some(d) = valid_date(2000 + n(&c, 1) as i32, n(&c, 2) as u8, n(&c, 3) as u8) {
            return secs(d, n(&c, 4) as u8, n(&c, 5) as u8, n(&c, 6) as u8);
        }
    }
    if let Some(c) = FULL.captures(name) {
        if let Some(d) = valid_date(n(&c, 1) as i32, n(&c, 2) as u8, n(&c, 3) as u8) {
            if let Some(t) = secs(d, n(&c, 4) as u8, n(&c, 5) as u8, n(&c, 6) as u8) {
                return Some(t);
            }
        }
    }
    if let Some(c) = DAY.captures(name) {
        if let Some(d) = valid_date(n(&c, 1) as i32, n(&c, 2) as u8, n(&c, 3) as u8) {
            return secs(d, 12, 0, 0);
        }
    }
    if let Some(c) = EPOCH.captures(name) {
        let ms: i64 = c[1].parse().ok()?;
        let at = ms / 1000;
        let d = time::OffsetDateTime::from_unix_timestamp(at).ok()?;
        return valid_date(d.year(), d.month() as u8, d.day()).map(|_| at);
    }
    None
}

/// `Camera Uploads/2024/07/...` (the iOS app's folders) or `.../2024-07/...`.
fn from_folder(rel_path: &str) -> Option<i64> {
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|/)((?:19|20)\d{2})[/-](\d{2})(?:/|$)").unwrap());
    let dir = rel_path.rsplit_once('/').map(|x| x.0).unwrap_or("");
    let c = RE.captures(dir)?;
    let d = valid_date(c[1].parse().ok()?, c[2].parse().ok()?, 1)?;
    secs(d, 12, 0, 0)
}

pub fn taken(meta: &Meta, rel_path: &str, mtime_s: i64) -> Taken {
    let name = rel_path.rsplit('/').next().unwrap_or(rel_path);
    if let Some((at, off)) = meta.date_original.as_deref().and_then(parse_exif) {
        let off = off.or_else(|| meta.offset_original.as_deref().and_then(parse_offset));
        return Taken { at, tz_offset: off, src: "exif" };
    }
    // QuickTime CreationDate carries the local offset (iPhone videos)
    if let Some((at, off)) = meta.creation_date.as_deref().and_then(parse_exif) {
        return Taken { at, tz_offset: off, src: "quicktime" };
    }
    if let Some(at) = from_name(name) {
        return Taken { at, tz_offset: None, src: "filename" };
    }
    if let Some((at, off)) = meta.create_date.as_deref().and_then(parse_exif) {
        // QuickTime CreateDate is UTC; exiftool (QuickTimeUTC + container TZ) already shifted it to local
        return Taken { at, tz_offset: off, src: "createdate" };
    }
    if let Some(at) = from_folder(rel_path) {
        return Taken { at, tz_offset: None, src: "folder" };
    }
    // mtime is a real instant; show it in the server's local time (TZ)
    let off = local_offset_secs(mtime_s);
    Taken { at: mtime_s + off, tz_offset: None, src: "mtime" }
}

/// The server's UTC offset (seconds) at `t`, from the C library's tz database (TZ env).
pub fn local_offset_secs(t: i64) -> i64 {
    let tt = t as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: localtime_r is thread-safe and writes only into `tm`
    if unsafe { libc::localtime_r(&tt, &mut tm) }.is_null() { 0 } else { tm.tm_gmtoff as i64 }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ymd(t: i64) -> String {
        let d = time::OffsetDateTime::from_unix_timestamp(t).unwrap();
        format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", d.year(), d.month() as u8, d.day(), d.hour(), d.minute(), d.second())
    }
    #[test]
    fn names() {
        assert_eq!(ymd(from_name("PXL_20231202_154521637.mp4").unwrap()), "2023-12-02 15:45:21");
        assert_eq!(ymd(from_name("IMG_20210504_101112.jpg").unwrap()), "2021-05-04 10:11:12");
        assert_eq!(ymd(from_name("26-09-10 14-47-02 0015.heic").unwrap()), "2026-09-10 14:47:02");
        assert_eq!(ymd(from_name("Screenshot_2022-03-01-10-11-12.png").unwrap()), "2022-03-01 10:11:12");
        assert_eq!(ymd(from_name("VID-20200101-WA0003.mp4").unwrap()), "2020-01-01 12:00:00");
        assert_eq!(ymd(from_name("1650000000000.jpg").unwrap()), "2022-04-15 05:20:00");
        assert!(from_name("IMG_1234.JPG").is_none());
        assert!(from_name("Screenshot (24).png").is_none());
    }
    #[test]
    fn exif_dates() {
        let (t, off) = parse_exif("2026:08:06 22:41:11-04:00").unwrap();
        assert_eq!(ymd(t), "2026-08-06 22:41:11");
        assert_eq!(off, Some(-240));
        assert_eq!(parse_exif("0000:00:00 00:00:00"), None);
        assert_eq!(parse_offset("+05:30"), Some(330));
    }
}

//! Metadata through exiftool in `-stay_open` mode: one long-lived Perl process per worker, so reading a
//! file costs a few milliseconds instead of a process start. Also writes metadata (dates, GPS, captions).
use anyhow::{Context, Result, anyhow, bail};
use serde::Deserialize;
use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex};

pub struct ExifTool {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    seq: u64,
}

impl ExifTool {
    pub fn spawn() -> Result<ExifTool> {
        let mut child = Command::new("exiftool")
            .args(["-stay_open", "True", "-@", "-", "-common_args", "-charset", "filename=utf8", "-charset", "utf8"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("start exiftool")?;
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        Ok(ExifTool { child, stdin, stdout, seq: 0 })
    }

    /// Run one exiftool command (one argument per element) and return its stdout.
    pub fn run(&mut self, args: &[&str]) -> Result<String> {
        self.seq += 1;
        let mut req = String::new();
        for a in args {
            if a.contains('\n') {
                bail!("newline in exiftool argument");
            }
            req.push_str(a);
            req.push('\n');
        }
        req.push_str(&format!("-execute{}\n", self.seq));
        self.stdin.write_all(req.as_bytes())?;
        self.stdin.flush()?;
        let marker = format!("{{ready{}}}", self.seq);
        let mut out = String::new();
        loop {
            let mut line = String::new();
            if self.stdout.read_line(&mut line)? == 0 {
                bail!("exiftool exited");
            }
            if line.trim_end() == marker {
                break;
            }
            out.push_str(&line);
        }
        Ok(out)
    }
}

impl Drop for ExifTool {
    fn drop(&mut self) {
        let _ = self.stdin.write_all(b"-stay_open\nFalse\n");
        let _ = self.stdin.flush();
        let _ = self.child.wait();
    }
}

/// A fixed pool of exiftool processes shared by worker threads.
#[derive(Clone)]
pub struct ExifPool(Arc<(Mutex<Vec<ExifTool>>, Condvar)>);

impl ExifPool {
    pub fn new(n: usize) -> Result<ExifPool> {
        let mut v = Vec::new();
        for _ in 0..n {
            v.push(ExifTool::spawn()?);
        }
        Ok(ExifPool(Arc::new((Mutex::new(v), Condvar::new()))))
    }
    pub fn with<T>(&self, f: impl FnOnce(&mut ExifTool) -> Result<T>) -> Result<T> {
        let (lock, cv) = &*self.0;
        let mut g = lock.lock().unwrap();
        while g.is_empty() {
            g = cv.wait(g).unwrap();
        }
        let mut et = g.pop().unwrap();
        drop(g);
        let r = f(&mut et);
        // a crashed process is replaced rather than returned to the pool
        let et = match &r {
            Err(e) if e.to_string().contains("exiftool exited") => ExifTool::spawn().unwrap_or(et),
            _ => et,
        };
        lock.lock().unwrap().push(et);
        cv.notify_one();
        r
    }

    pub fn read(&self, path: &Path) -> Result<Meta> {
        let p = path.to_str().ok_or_else(|| anyhow!("non-UTF-8 path"))?;
        let out = self.with(|et| et.run(&READ_ARGS.iter().copied().chain([p]).collect::<Vec<_>>()))?;
        let mut v: Vec<Value> = serde_json::from_str(&out).with_context(|| format!("exiftool json for {p}"))?;
        let v = v.pop().ok_or_else(|| anyhow!("no exiftool output for {p}"))?;
        Ok(Meta::from_json(&v))
    }
}

const READ_ARGS: &[&str] = &[
    "-j", "-n", "-q", "-q", "-api", "QuickTimeUTC", "-api", "ImageHashType=MD5", "-api", "LargeFileSupport=1",
    "-FileType", "-MIMEType", "-ImageWidth", "-ImageHeight", "-Orientation", "-Rotation",
    "-DateTimeOriginal", "-OffsetTimeOriginal", "-CreateDate", "-CreationDate",
    "-GPSLatitude", "-GPSLongitude", "-GPSAltitude", "-Make", "-Model", "-LensModel",
    "-FNumber", "-ExposureTime", "-ISO", "-FocalLength", "-Duration",
    "-ImageDescription", "-XMP-dc:Description", "-Caption-Abstract", "-UserComment", "-Software",
    "-ContentIdentifier", "-CompressorID", "-ImageDataHash",
];

#[derive(Debug, Default, Clone, Deserialize, serde::Serialize)]
pub struct Meta {
    pub file_type: String,
    pub mime: String,
    pub width: i64,
    pub height: i64,
    pub orientation: i64,
    pub rotation: i64,
    pub date_original: Option<String>,
    pub offset_original: Option<String>,
    pub create_date: Option<String>,
    pub creation_date: Option<String>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub alt: Option<f64>,
    pub make: Option<String>,
    pub model: Option<String>,
    pub lens: Option<String>,
    pub fnumber: Option<f64>,
    pub exposure: Option<f64>,
    pub iso: Option<i64>,
    pub focal: Option<f64>,
    pub duration: Option<f64>,
    pub description: Option<String>,
    pub user_comment: Option<String>,
    pub software: Option<String>,
    pub content_id: Option<String>,
    pub codec: Option<String>,
    pub media_hash: Option<String>,
}

fn s(v: &Value, k: &str) -> Option<String> {
    match v.get(k)? {
        Value::String(x) => {
            let t = x.trim();
            (!t.is_empty()).then(|| t.to_string())
        }
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}
fn f(v: &Value, k: &str) -> Option<f64> {
    match v.get(k)? {
        Value::Number(n) => n.as_f64(),
        Value::String(x) => x.trim().parse().ok(),
        _ => None,
    }
}

impl Meta {
    fn from_json(v: &Value) -> Meta {
        let lat = f(v, "GPSLatitude");
        let lon = f(v, "GPSLongitude");
        // 0,0 is what some apps write when there is no fix
        let (lat, lon) = match (lat, lon) {
            (Some(a), Some(b)) if (a.abs() > 1e-6 || b.abs() > 1e-6) && a.abs() <= 90.0 && b.abs() <= 180.0 => (Some(a), Some(b)),
            _ => (None, None),
        };
        Meta {
            file_type: s(v, "FileType").unwrap_or_default(),
            mime: s(v, "MIMEType").unwrap_or_else(|| "application/octet-stream".into()),
            width: f(v, "ImageWidth").unwrap_or(0.0) as i64,
            height: f(v, "ImageHeight").unwrap_or(0.0) as i64,
            orientation: f(v, "Orientation").map(|x| x as i64).filter(|o| (1..=8).contains(o)).unwrap_or(1),
            rotation: f(v, "Rotation").unwrap_or(0.0) as i64,
            date_original: s(v, "DateTimeOriginal"),
            offset_original: s(v, "OffsetTimeOriginal"),
            create_date: s(v, "CreateDate"),
            creation_date: s(v, "CreationDate"),
            lat,
            lon,
            alt: f(v, "GPSAltitude"),
            make: s(v, "Make").filter(|m| !matches!(m.to_lowercase().as_str(), "unknown" | "none")),
            model: s(v, "Model"),
            lens: s(v, "LensModel"),
            fnumber: f(v, "FNumber"),
            exposure: f(v, "ExposureTime"),
            iso: f(v, "ISO").map(|x| x as i64),
            focal: f(v, "FocalLength"),
            duration: f(v, "Duration"),
            description: s(v, "Description").or_else(|| s(v, "ImageDescription")).or_else(|| s(v, "Caption-Abstract"))
                .filter(|d| !is_junk_description(d)),
            user_comment: s(v, "UserComment"),
            software: s(v, "Software"),
            content_id: s(v, "ContentIdentifier"),
            codec: s(v, "CompressorID"),
            media_hash: s(v, "ImageDataHash"),
        }
    }

    pub fn is_video(&self) -> bool {
        self.mime.starts_with("video/")
    }

    /// Width and height as displayed (EXIF orientation 5..8 and video rotation 90/270 swap them).
    pub fn display_dims(&self) -> (i64, i64) {
        let swap = if self.is_video() { self.rotation.rem_euclid(180) == 90 } else { self.orientation >= 5 };
        if swap { (self.height, self.width) } else { (self.width, self.height) }
    }
}

/// Camera firmware fills ImageDescription with placeholders; they are not captions.
fn is_junk_description(d: &str) -> bool {
    let l = d.trim().to_lowercase();
    l.is_empty() || l.chars().all(|c| c == '?' || c.is_whitespace())
        || matches!(l.as_str(), "default" | "image" | "jpeg" | "olympus digital camera" | "sony dsc" | "samsung" | "sdr" | "hdr")
}

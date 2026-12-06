//! A thin, safe wrapper over the few libvips C calls the app needs. The `libvips` crate's generated
//! `*_with_opts` helpers pass every option by name and break on libvips 8.16 (Debian trixie), so we
//! call the variadic C API directly and pass only the options we set.
use anyhow::{Result, anyhow};
use libvips::bindings as b;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr::null_mut;

pub struct Image(*mut b::VipsImage);
// libvips images are immutable and reference-counted; sharing across threads is supported
unsafe impl Send for Image {}

impl Drop for Image {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { b::g_object_unref(self.0 as *mut c_void) };
        }
    }
}

fn err(what: &str) -> anyhow::Error {
    // SAFETY: vips_error_buffer returns a NUL-terminated string owned by libvips
    let detail = unsafe {
        let p = b::vips_error_buffer();
        let s = if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().trim().to_string() };
        b::vips_error_clear();
        s
    };
    anyhow!("vips {what}: {detail}")
}

fn wrap(rc: c_int, out: *mut b::VipsImage, what: &str) -> Result<Image> {
    if rc != 0 || out.is_null() { Err(err(what)) } else { Ok(Image(out)) }
}

macro_rules! cs {
    ($s:expr) => {
        concat!($s, "\0").as_ptr() as *const c_char
    };
}

pub const SIZE_DOWN: c_int = 2;
pub const SIZE_FORCE: c_int = 3;

impl Image {
    /// Shrink-on-load thumbnail from a file, upright (EXIF orientation applied).
    pub fn thumbnail(path: &str, w: i32, h: i32, size: c_int) -> Result<Image> {
        let p = CString::new(path)?;
        let mut out = null_mut();
        let rc = unsafe { b::vips_thumbnail(p.as_ptr(), &mut out, w, cs!("height"), h as c_int, cs!("size"), size, null_mut::<c_char>()) };
        wrap(rc, out, "thumbnail")
    }

    /// Like [`Image::thumbnail`], with the colours turned into sRGB (so the result needs no ICC
    /// profile: a share link's copy keeps no metadata at all).
    pub fn thumbnail_srgb(path: &str, w: i32, h: i32, size: c_int) -> Result<Image> {
        let p = CString::new(path)?;
        let mut out = null_mut();
        let rc = unsafe {
            b::vips_thumbnail(p.as_ptr(), &mut out, w, cs!("height"), h as c_int, cs!("size"), size, cs!("export_profile"), cs!("srgb"), null_mut::<c_char>())
        };
        wrap(rc, out, "thumbnail")
    }

    pub fn from_buffer(buf: &[u8]) -> Result<Image> {
        let out = unsafe { b::vips_image_new_from_buffer(buf.as_ptr() as *const c_void, buf.len() as u64, cs!(""), null_mut::<c_char>()) };
        // the buffer must outlive lazy decoding: force a copy into memory
        let img = wrap(0, out, "load buffer")?;
        let m = unsafe { b::vips_image_copy_memory(img.0) };
        if m.is_null() {
            return Err(err("copy_memory"));
        }
        Ok(Image(m))
    }

    /// Full-resolution image from a file, turned upright (EXIF orientation applied).
    pub fn open_upright(path: &str) -> Result<Image> {
        let p = CString::new(path)?;
        let img = unsafe { b::vips_image_new_from_file(p.as_ptr(), null_mut::<c_char>()) };
        let img = wrap(0, img, "open")?;
        let mut out = null_mut();
        let rc = unsafe { b::vips_autorot(img.0, &mut out, null_mut::<c_char>()) };
        wrap(rc, out, "autorot")
    }

    /// Rotate by any angle (degrees, clockwise), corners filled black.
    pub fn rotate_any(&self, deg: f64) -> Result<Image> {
        let mut out = null_mut();
        let rc = unsafe { b::vips_rotate(self.0, &mut out, deg, null_mut::<c_char>()) };
        wrap(rc, out, "rotate")
    }

    /// 8-bit pixels from memory (3 = RGB, 4 = RGBA).
    pub fn from_pixels(px: &[u8], w: i32, h: i32, bands: i32) -> Result<Image> {
        let out = unsafe { b::vips_image_new_from_memory_copy(px.as_ptr() as *const c_void, px.len() as u64, w, h, bands, b::VipsBandFormat_VIPS_FORMAT_UCHAR) };
        wrap(0, out, "from memory")
    }

    pub fn icc(&self) -> Option<Vec<u8>> {
        let mut data: *const c_void = std::ptr::null();
        let mut len: u64 = 0;
        unsafe {
            if b::vips_image_get_typeof(self.0, cs!("icc-profile-data")) == 0 {
                return None;
            }
            if b::vips_image_get_blob(self.0, cs!("icc-profile-data"), &mut data, &mut len) != 0 || data.is_null() {
                return None;
            }
            Some(std::slice::from_raw_parts(data as *const u8, len as usize).to_vec())
        }
    }

    pub fn set_icc(&self, icc: &[u8]) {
        unsafe { b::vips_image_set_blob_copy(self.0, cs!("icc-profile-data"), icc.as_ptr() as *const c_void, icc.len() as u64) };
    }

    pub fn has_alpha(&self) -> bool {
        unsafe { b::vips_image_hasalpha(self.0) != 0 }
    }

    /// 8-bit sRGB pixels, keeping alpha only if the image has it: (w, h, bands, pixels).
    pub fn pixels(&self) -> Result<(i32, i32, i32, Vec<u8>)> {
        let alpha = self.has_alpha();
        let (w, h, px) = self.rgba()?;
        if alpha {
            return Ok((w as i32, h as i32, 4, px));
        }
        let mut rgb = Vec::with_capacity(w * h * 3);
        for c in px.chunks_exact(4) {
            rgb.extend_from_slice(&c[..3]);
        }
        Ok((w as i32, h as i32, 3, rgb))
    }

    /// Decode fully into memory, so several outputs can be derived without re-reading the file.
    pub fn materialize(self) -> Result<Image> {
        let m = unsafe { b::vips_image_copy_memory(self.0) };
        if m.is_null() {
            return Err(err("copy_memory"));
        }
        Ok(Image(m))
    }

    pub fn thumbnail_image(&self, w: i32, h: i32, size: c_int) -> Result<Image> {
        let mut out = null_mut();
        let rc = unsafe { b::vips_thumbnail_image(self.0, &mut out, w, cs!("height"), h as c_int, cs!("size"), size, null_mut::<c_char>()) };
        wrap(rc, out, "thumbnail_image")
    }

    pub fn crop(&self, left: i32, top: i32, w: i32, h: i32) -> Result<Image> {
        let mut out = null_mut();
        let rc = unsafe { b::vips_crop(self.0, &mut out, left, top, w.max(1), h.max(1), null_mut::<c_char>()) };
        wrap(rc, out, "crop")
    }

    /// angle: 0, 90, 180, 270 (clockwise)
    pub fn rot(&self, angle: i32) -> Result<Image> {
        let a = match angle.rem_euclid(360) { 90 => 1, 180 => 2, 270 => 3, _ => 0 };
        let mut out = null_mut();
        let rc = unsafe { b::vips_rot(self.0, &mut out, a as b::VipsAngle, null_mut::<c_char>()) };
        wrap(rc, out, "rot")
    }

    /// horizontal = mirror left-right
    pub fn flip(&self, horizontal: bool) -> Result<Image> {
        let mut out = null_mut();
        let d = if horizontal { 0 } else { 1 };
        let rc = unsafe { b::vips_flip(self.0, &mut out, d as b::VipsDirection, null_mut::<c_char>()) };
        wrap(rc, out, "flip")
    }

    /// Apply an EXIF orientation (1..8) to pixels that carry none.
    pub fn orient(self, o: i64) -> Result<Image> {
        Ok(match o {
            2 => self.flip(true)?,
            3 => self.rot(180)?,
            4 => self.flip(false)?,
            5 => self.rot(90)?.flip(true)?,
            6 => self.rot(90)?,
            7 => self.rot(270)?.flip(true)?,
            8 => self.rot(270)?,
            _ => self,
        })
    }

    pub fn width(&self) -> i32 {
        unsafe { b::vips_image_get_width(self.0) }
    }
    pub fn height(&self) -> i32 {
        unsafe { b::vips_image_get_height(self.0) }
    }

    /// Encode with a libvips suffix and options, e.g. ".webp[Q=78,keep=icc]".
    pub fn save(&self, suffix: &str) -> Result<Vec<u8>> {
        let s = CString::new(suffix)?;
        let mut buf: *mut c_void = null_mut();
        let mut len: u64 = 0;
        let rc = unsafe { b::vips_image_write_to_buffer(self.0, s.as_ptr(), &mut buf, &mut len, null_mut::<c_char>()) };
        if rc != 0 || buf.is_null() {
            return Err(err("save"));
        }
        let v = unsafe { std::slice::from_raw_parts(buf as *const u8, len as usize) }.to_vec();
        unsafe { b::g_free(buf) };
        Ok(v)
    }

    /// 8-bit sRGB RGBA pixels.
    pub fn rgba(&self) -> Result<(usize, usize, Vec<u8>)> {
        let mut out = null_mut();
        let rc = unsafe { b::vips_colourspace(self.0, &mut out, b::VipsInterpretation_VIPS_INTERPRETATION_sRGB, null_mut::<c_char>()) };
        let mut im = wrap(rc, out, "colourspace")?;
        if unsafe { b::vips_image_get_format(im.0) } != b::VipsBandFormat_VIPS_FORMAT_UCHAR {
            let mut o = null_mut();
            let rc = unsafe { b::vips_cast(im.0, &mut o, b::VipsBandFormat_VIPS_FORMAT_UCHAR, null_mut::<c_char>()) };
            im = wrap(rc, o, "cast")?;
        }
        let bands = unsafe { b::vips_image_get_bands(im.0) };
        if bands == 1 || bands == 2 {
            let mut o = null_mut();
            let rc = unsafe { b::vips_colourspace(im.0, &mut o, b::VipsInterpretation_VIPS_INTERPRETATION_sRGB, null_mut::<c_char>()) };
            im = wrap(rc, o, "colourspace grey")?;
        }
        if unsafe { b::vips_image_hasalpha(im.0) } == 0 {
            let mut o = null_mut();
            let rc = unsafe { b::vips_bandjoin_const1(im.0, &mut o, 255.0, null_mut::<c_char>()) };
            im = wrap(rc, o, "bandjoin")?;
        }
        let (w, h) = (im.width() as usize, im.height() as usize);
        let mut len: u64 = 0;
        let p = unsafe { b::vips_image_write_to_memory(im.0, &mut len) };
        if p.is_null() {
            return Err(err("write_to_memory"));
        }
        let all = unsafe { std::slice::from_raw_parts(p as *const u8, len as usize) }.to_vec();
        unsafe { b::g_free(p) };
        let n = w * h * 4;
        if all.len() < n {
            return Err(anyhow!("unexpected pixel buffer {} < {n}", all.len()));
        }
        Ok((w, h, all[..n].to_vec()))
    }

    /// Orientation tag on the decoded image (1 when absent).
    pub fn orientation(&self) -> i64 {
        let mut v: c_int = 1;
        unsafe {
            if b::vips_image_get_typeof(self.0, cs!("orientation")) != 0 {
                b::vips_image_get_int(self.0, cs!("orientation"), &mut v);
            }
        }
        v as i64
    }
}

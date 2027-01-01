//! Near-identical photos. Read-only. Pictures are read by Windows' own imaging
//! parts, which open iPhone HEIC photos only with Microsoft's HEIF extension.

use crate::shared::images::{bmp, group, pattern, Print};
use crate::win::files::{personal_files, roots};
use crate::win::folders::Folders;
use crate::win::safe_delete::{self, Guard, Policy};
use crate::win::scan::Scan;
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGR, IWICBitmapFrameDecode, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::Variant::VT_UI2;

const SMALLEST: u64 = 100_000;

struct Picture {
    width: usize,
    height: usize,
    /// Four bytes a pixel: blue, green, red and one unused.
    pixels: Vec<u8>,
}

/// Which way up the camera held it, as the photo records it; 1 when it does not say.
fn orientation(frame: &IWICBitmapFrameDecode) -> u16 {
    // SAFETY: the value is only read as the number it says it is.
    unsafe {
        let Ok(reader) = frame.GetMetadataQueryReader() else { return 1 };
        let mut value = PROPVARIANT::default();
        // JPEG keeps it in the first place, TIFF and HEIC in the second.
        let found = reader.GetMetadataByName(w!("/app1/ifd/{ushort=274}"), &mut value).is_ok() || reader.GetMetadataByName(w!("/ifd/{ushort=274}"), &mut value).is_ok();
        let inner = &value.Anonymous.Anonymous;
        if found && inner.vt == VT_UI2 { inner.Anonymous.uiVal } else { 1 }
    }
}

/// Turns and mirrors the picture so it is the right way up.
fn upright(p: Picture, orientation: u16) -> Picture {
    if !(2..=8).contains(&orientation) {
        return p;
    }
    let (w, h) = (p.width, p.height);
    let (width, height) = if orientation >= 5 { (h, w) } else { (w, h) };
    let mut pixels = vec![0; p.pixels.len()];
    for y in 0..height {
        for x in 0..width {
            let (sx, sy) = match orientation {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (y, h - 1 - x),
                7 => (w - 1 - y, h - 1 - x),
                _ => (w - 1 - y, x),
            };
            pixels[(y * width + x) * 4..][..4].copy_from_slice(&p.pixels[(sy * w + sx) * 4..][..4]);
        }
    }
    Picture { width, height, pixels }
}

fn decode(path: &Path, side: u32) -> windows::core::Result<Picture> {
    // SAFETY: ordinary COM calls; the buffer is exactly the size asked for.
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let decoder = factory.CreateDecoderFromFilename(&HSTRING::from(path.as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let frame = decoder.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h)?;
        let longest = w.max(h).max(1);
        let scale = |n: u32| if longest > side { ((u64::from(n) * u64::from(side) / u64::from(longest)) as u32).max(1) } else { n.max(1) };
        let (w, h) = (scale(w), scale(h));
        let scaler = factory.CreateBitmapScaler()?;
        scaler.Initialize(&frame, w, h, WICBitmapInterpolationModeFant)?;
        let converter = factory.CreateFormatConverter()?;
        converter.Initialize(&scaler, &GUID_WICPixelFormat32bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut pixels = vec![0u8; w as usize * h as usize * 4];
        converter.CopyPixels(std::ptr::null(), w * 4, &mut pixels)?;
        Ok(upright(Picture { width: w as usize, height: h as usize, pixels }, orientation(&frame)))
    }
}

/// A reduced copy of a picture, at most `side` pixels, turned the right way up.
fn thumbnail(path: &Path, side: u32) -> Option<Picture> {
    // SAFETY: paired with CoUninitialize, after every COM object is dropped.
    let started = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    let picture = decode(path, side).ok();
    if started {
        unsafe { CoUninitialize() };
    }
    picture
}

/// A 9 by 8 grey copy, each square the average of what it covers.
fn grey(p: &Picture) -> Vec<u8> {
    (0..72)
        .map(|i| {
            let span = |at: usize, of: usize, size: usize| (at * size / of, ((at + 1) * size).div_ceil(of));
            let ((x0, x1), (y0, y1)) = (span(i % 9, 9, p.width), span(i / 9, 8, p.height));
            let (mut sum, mut n) = (0u32, 0u32);
            for y in y0..y1 {
                for px in p.pixels[(y * p.width + x0) * 4..(y * p.width + x1) * 4].chunks_exact(4) {
                    sum += (u32::from(px[0]) * 11 + u32::from(px[1]) * 59 + u32::from(px[2]) * 30) / 100;
                    n += 1;
                }
            }
            (sum / n.max(1)) as u8
        })
        .collect()
}

fn fingerprint(path: PathBuf, bytes: u64) -> Option<Print> {
    let picture = thumbnail(&path, 64)?;
    let hash = pattern(&grey(&picture))?;
    Some(Print { path, bytes, hash, shape: picture.width as f64 / picture.height.max(1) as f64 })
}

pub fn similar(folders: &Folders) -> Scan {
    let guard = Guard::new(folders);
    let mut pictures = Vec::new();
    let mut root_of = HashMap::new();
    for root in roots(folders) {
        personal_files(&root, &mut |p, m| {
            let kind = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            if m.len() >= SMALLEST && ["jpg", "jpeg", "png", "heic", "heif", "tif", "tiff", "webp", "bmp"].contains(&kind.as_str()) {
                pictures.push((p.to_path_buf(), m.len()));
                root_of.insert(p.to_path_buf(), root.clone());
            }
        });
    }
    let prints: Vec<Print> = pictures.into_par_iter().filter_map(|(p, bytes)| fingerprint(p, bytes)).collect();
    let mut out = Scan::default();
    for (n, pictures) in group(prints).into_iter().enumerate() {
        for (i, picture) in pictures.into_iter().enumerate() {
            let plan = safe_delete::preview_as(Policy::Personal, &guard, &root_of[&picture.path], std::slice::from_ref(&picture.path));
            // Alike is not the same, so nothing is ticked.
            out.add_if(&folders.home, plan, false, |_, f, _| {
                f.rule = "similar";
                f.group = n as u32;
                f.note = if i == 0 { "best" } else { "" };
            });
        }
    }
    out
}

/// A small picture for the screen, as BMP bytes.
pub fn preview(path: &Path) -> Option<Vec<u8>> {
    let mut p = thumbnail(path, 220)?;
    // `bmp` takes red first; Windows gave blue first.
    p.pixels.chunks_exact_mut(4).for_each(|px| px.swap(0, 2));
    Some(bmp(&p.pixels, p.width, p.height))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win::safe_delete::tests::Fake;

    /// A picture with soft blocks; `seed` changes the pattern, `tint` nudges brightness.
    fn picture(w: usize, h: usize, seed: usize, tint: u8) -> Vec<u8> {
        let mut rgbx = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let cell = (x * 9 / w) * 7 + (y * 8 / h) * 13 + seed * 29;
                let v = ((cell * cell + cell * seed) % 200) as u8 + tint;
                rgbx.extend([v, v, v, 255]);
            }
        }
        rgbx
    }

    #[test]
    fn alike_pictures_group_and_different_ones_do_not() {
        let f = Fake::new("images");
        let dir = f.path("Pictures");
        std::fs::create_dir_all(&dir).unwrap();
        for (name, w, h, seed, tint) in [("a.bmp", 450, 400, 1, 0), ("b.bmp", 360, 320, 1, 2), ("c.bmp", 450, 400, 4, 0)] {
            std::fs::write(dir.join(name), bmp(&picture(w, h, seed, tint), w, h)).unwrap();
        }
        let got: Vec<_> = similar(&f.folders()).found.into_iter().map(|x| (x.name, x.note, x.selected)).collect();
        assert_eq!(got, [("a.bmp".to_string(), "best", false), ("b.bmp".to_string(), "", false)]);
        assert!(preview(&dir.join("a.bmp")).is_some_and(|b| b.starts_with(b"BM")));
    }

    #[test]
    fn a_turned_photo_is_stood_up() {
        // Two pixels side by side, marked "turn a quarter clockwise".
        let p = upright(Picture { width: 2, height: 1, pixels: vec![1, 1, 1, 0, 2, 2, 2, 0] }, 6);
        assert_eq!((p.width, p.height, p.pixels[0], p.pixels[4]), (1, 2, 1, 2));
    }
}

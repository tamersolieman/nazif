//! Near-identical photos. Read-only. Two pictures match when a small grey copy of
//! each has almost the same light and dark pattern.

use crate::mac::files::roots;
use crate::mac::safe_delete::{self, Guard, Policy};
use crate::mac::scan::Scan;
use crate::mac::walk::personal_files;
use objc2_core_foundation::{CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType, CFURL};
use objc2_core_graphics::{CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo};
use objc2_image_io::{kCGImageSourceCreateThumbnailFromImageAlways, kCGImageSourceCreateThumbnailWithTransform, kCGImageSourceThumbnailMaxPixelSize, CGImageSource};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

const SMALLEST: u64 = 100_000;
const CLOSE: u32 = 5;

/// A reduced copy of a picture, at most `side` pixels, turned the right way up.
fn thumbnail(path: &Path, side: i32) -> Option<CFRetained<CGImage>> {
    let url = CFURL::from_file_path(path)?;
    let source = unsafe { CGImageSource::with_url(&url, None) }?;
    let size = CFNumber::new_i32(side);
    let yes = CFBoolean::new(true);
    let keys: [&CFString; 3] = unsafe { [kCGImageSourceCreateThumbnailFromImageAlways, kCGImageSourceCreateThumbnailWithTransform, kCGImageSourceThumbnailMaxPixelSize] };
    let values: [&CFType; 3] = [yes.as_ref(), yes.as_ref(), size.as_ref()];
    let options = CFDictionary::from_slices(&keys, &values);
    unsafe { source.thumbnail_at_index(0, Some(options.as_opaque())) }
}

/// Draws into a buffer of the given size; `bytes` per pixel is 1 (grey) or 4 (colour).
fn draw(image: &CGImage, width: usize, height: usize, bytes: usize) -> Option<Vec<u8>> {
    let mut pixels = vec![0u8; width * height * bytes];
    let space = if bytes == 1 { CGColorSpace::new_device_gray() } else { CGColorSpace::new_device_rgb() }?;
    let layout = if bytes == 1 { CGImageAlphaInfo::None.0 } else { CGImageAlphaInfo::NoneSkipLast.0 };
    let context = unsafe { CGBitmapContextCreate(pixels.as_mut_ptr().cast(), width, height, 8, width * bytes, Some(&space), layout) }?;
    let area = objc2_core_foundation::CGRect::new(objc2_core_foundation::CGPoint::new(0.0, 0.0), objc2_core_foundation::CGSize::new(width as f64, height as f64));
    CGContext::draw_image(Some(&context), area, Some(image));
    drop(context);
    Some(pixels)
}

struct Print {
    path: PathBuf,
    bytes: u64,
    hash: u64,
    shape: f64,
}

fn fingerprint(path: PathBuf, bytes: u64) -> Option<Print> {
    let image = thumbnail(&path, 64)?;
    let (w, h) = (CGImage::width(Some(&image)), CGImage::height(Some(&image)));
    let grey = draw(&image, 9, 8, 1)?;
    let hash = (0..64).fold(0u64, |bits, i| bits << 1 | u64::from(grey[i / 8 * 9 + i % 8] > grey[i / 8 * 9 + i % 8 + 1]));
    // A blank or evenly shaded picture looks like every other one.
    (6..=58).contains(&hash.count_ones()).then(|| Print { path, bytes, hash, shape: w as f64 / h.max(1) as f64 })
}

fn alike(a: &Print, b: &Print) -> bool {
    (a.hash ^ b.hash).count_ones() <= CLOSE && (a.shape - b.shape).abs() < 0.05
}

/// Each group is compared with its first picture, so likeness cannot drift.
fn group(mut prints: Vec<Print>) -> Vec<Vec<Print>> {
    // The biggest first: it is the one suggested to keep.
    prints.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.path.cmp(&b.path)));
    let mut groups: Vec<Vec<Print>> = Vec::new();
    for p in prints {
        match groups.iter_mut().find(|g| alike(&g[0], &p)) {
            Some(g) => g.push(p),
            None => groups.push(vec![p]),
        }
    }
    groups.retain(|g| g.len() > 1);
    groups.sort_by_key(|g| std::cmp::Reverse(g[1..].iter().map(|p| p.bytes).sum::<u64>()));
    groups
}

pub fn similar(home: &Path) -> Scan {
    let guard = Guard::new(home);
    let home = home.canonicalize().unwrap_or_else(|_| home.to_path_buf());
    let mut pictures = Vec::new();
    for root in roots(&home) {
        personal_files(&root, &mut |p, m| {
            let kind = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            if m.len() >= SMALLEST && ["jpg", "jpeg", "png", "heic", "heif", "tif", "tiff", "webp"].contains(&kind.as_str()) {
                pictures.push((p.to_path_buf(), m.len()));
            }
        });
    }
    let prints: Vec<Print> = pictures.into_par_iter().filter_map(|(p, bytes)| fingerprint(p, bytes)).collect();
    let mut out = Scan::default();
    for (n, pictures) in group(prints).into_iter().enumerate() {
        let paths: Vec<PathBuf> = pictures.into_iter().map(|p| p.path).collect();
        let plan = safe_delete::preview_as(Policy::Personal, &guard, &home, &paths);
        // Alike is not the same, so nothing is ticked.
        out.add(&home, plan, |i, f| {
            f.rule = "similar";
            f.group = n as u32;
            f.note = if i == 0 { "best" } else { "" };
            true
        });
    }
    out
}

/// A small picture for the screen, as BMP bytes.
pub fn preview(path: &Path) -> Option<Vec<u8>> {
    let image = thumbnail(path, 220)?;
    let (w, h) = (CGImage::width(Some(&image)), CGImage::height(Some(&image)));
    Some(bmp(&draw(&image, w, h, 4)?, w, h))
}

/// `rgbx` rows run top to bottom.
fn bmp(rgbx: &[u8], w: usize, h: usize) -> Vec<u8> {
    let data = w * h * 4;
    let mut out = Vec::with_capacity(54 + data);
    out.extend(b"BM");
    out.extend((54 + data as u32 as usize).to_le_bytes()[..4].iter());
    out.extend([0; 4]);
    out.extend(54u32.to_le_bytes());
    out.extend(40u32.to_le_bytes());
    out.extend((w as i32).to_le_bytes());
    // Negative height: the first row is the top one.
    out.extend((-(h as i32)).to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend([0; 24]);
    for p in rgbx.chunks_exact(4) {
        out.extend([p[2], p[1], p[0], 255]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mac::scan::tests::Fake;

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
        let dir = f.0.join("Pictures");
        std::fs::create_dir_all(&dir).unwrap();
        for (name, w, h, seed, tint) in [("a.bmp", 450, 400, 1, 0), ("b.bmp", 360, 320, 1, 2), ("c.bmp", 450, 400, 4, 0)] {
            std::fs::write(dir.join(name), bmp(&picture(w, h, seed, tint), w, h)).unwrap();
        }
        let prints = ["a.bmp", "b.bmp", "c.bmp"].iter().filter_map(|n| fingerprint(dir.join(n), std::fs::metadata(dir.join(n)).unwrap().len())).collect::<Vec<_>>();
        assert_eq!(prints.len(), 3);
        let groups = group(prints);
        let names: Vec<_> = groups.iter().map(|g| g.iter().map(|p| crate::mac::scan::name_of(&p.path)).collect::<Vec<_>>()).collect();
        assert_eq!(names, [["a.bmp", "b.bmp"]]);
        assert!(preview(&dir.join("a.bmp")).is_some_and(|b| b.starts_with(b"BM")));
    }
}

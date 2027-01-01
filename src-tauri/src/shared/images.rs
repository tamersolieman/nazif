//! What both systems do with pictures once they have read them.

use std::path::PathBuf;

const CLOSE: u32 = 5;

pub struct Print {
    pub path: PathBuf,
    pub bytes: u64,
    pub hash: u64,
    pub shape: f64,
}

/// The light and dark pattern of a 9 by 8 grey picture. None for one so blank or
/// evenly shaded that it looks like every other.
pub fn pattern(grey: &[u8]) -> Option<u64> {
    let hash = (0..64).fold(0u64, |bits, i| bits << 1 | u64::from(grey[i / 8 * 9 + i % 8] > grey[i / 8 * 9 + i % 8 + 1]));
    (6..=58).contains(&hash.count_ones()).then_some(hash)
}

fn alike(a: &Print, b: &Print) -> bool {
    (a.hash ^ b.hash).count_ones() <= CLOSE && (a.shape - b.shape).abs() < 0.05
}

/// Each group is compared with its first picture, so likeness cannot drift.
pub fn group(mut prints: Vec<Print>) -> Vec<Vec<Print>> {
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

/// `rgbx` rows run top to bottom.
pub fn bmp(rgbx: &[u8], w: usize, h: usize) -> Vec<u8> {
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

//! A small FAT reader and writer for the web UI's card panel
//! ([`crate::drive::card`]): the files in a card's root directory, listed,
//! read, written and removed, and a blank card made. It needs nothing but
//! `alloc`, so the browser build has it too: fstool, behind
//! [`crate::fat`], cannot be linked on wasm32 (Cargo.toml, `fstool`). The
//! panel uses this module on both backends, so the card a page makes is
//! the same bytes in the tab and over `wltemu serve`; the tests check that
//! fstool reads what this writes and the other way round.
//!
//! What it implements, from Microsoft's *FAT32 File System Specification*
//! (1.03, 2000; "the spec" below) and the SD Association's *Physical Layer
//! Simplified Specification*, Part 2 *File System*:
//!
//! * **Volumes**: an MBR's first FAT partition (types 0x01, 0x04, 0x06,
//!   0x0B, 0x0C, 0x0E) or a whole-device volume; FAT12, FAT16 and FAT32 by
//!   cluster count (the spec, "FAT Type Determination"). No GPT.
//! * **The root directory** only: the fixed region of FAT12/16, the cluster
//!   chain of FAT32 (grown by a cluster when full). Directories in it are
//!   listed, not entered.
//! * **Long names** (the spec, "FAT Long Directory Entries"): read with
//!   their checksum checked; written for any name that is not an upper-case
//!   8.3 name, with a `~N` short name (the spec's "numeric-tail" basis).
//! * **Writing** allocates the first free clusters, updates every FAT copy,
//!   and leaves FSInfo's free count "unknown" (0xFFFFFFFF), which the spec
//!   allows. Timestamps are a fixed instant, as [`crate::fat`]'s are.
//! * **A blank card** ([`format`]): an MBR with one partition 1 MiB in (63
//!   sectors in under 16 MiB), FAT16 with the spec's cluster size for its
//!   size ("FAT16 cluster sizes"), volume serial `WEMU`. Cards whose
//!   partition is too big for FAT16 (2 GiB and up) are refused: the panel
//!   makes 32 MiB ones.
//!
//! Not modelled: subdirectories (beyond listing), FAT mirroring flags,
//! FAT12 cards of more than 4084 clusters' worth (none exist).

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

/// Bytes per sector.
pub const SECTOR: usize = 512;
/// The volume serial number of every card [`format`] makes ("WEMU").
const VOLUME_ID: u32 = 0x5745_4d55;
/// 2024-01-01 00:00:00 as a FAT date and time.
const DATE: u16 = ((2024 - 1980) << 9) | (1 << 5) | 1;
const TIME: u16 = 0;

/// What went wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub String);

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(&self.0)
    }
}

fn bad<T>(s: impl Into<String>) -> Result<T, Error> {
    Err(Error(s.into()))
}

/// One entry of the root directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its long name if it has one, else its 8.3 name.
    pub name: String,
    /// Size in bytes (0 for a directory).
    pub len: u32,
    /// A directory.
    pub dir: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Fat12,
    Fat16,
    Fat32,
}

/// A mounted volume's geometry, in bytes from the start of the image.
#[derive(Debug, Clone, Copy)]
struct Vol {
    kind: Kind,
    cluster_bytes: usize,
    /// First FAT, its size, and how many.
    fat_at: usize,
    fat_bytes: usize,
    fats: usize,
    /// FAT12/16: the fixed root directory and its entry count.
    root_at: usize,
    root_entries: usize,
    /// FAT32: the root's first cluster.
    root_cluster: u32,
    /// Where cluster 2 starts.
    data_at: usize,
    /// Highest cluster number + 1.
    clusters_end: u32,
    /// FAT32: the FSInfo sector, if any.
    fsinfo_at: Option<usize>,
}

fn le16(b: &[u8], at: usize) -> usize {
    usize::from(u16::from_le_bytes([b[at], b[at + 1]]))
}

fn le32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// The BPB at `base`, if it is one.
fn bpb(img: &[u8], base: usize) -> Option<Vol> {
    let b = img.get(base..base + SECTOR)?;
    if b[510] != 0x55 || b[511] != 0xAA || !matches!(b[0], 0xEB | 0xE9) {
        return None;
    }
    let bps = le16(b, 11);
    let spc = usize::from(b[13]);
    let reserved = le16(b, 14);
    let fats = usize::from(b[16]);
    let root_entries = le16(b, 17);
    let total = match le16(b, 19) {
        0 => le32(b, 32) as usize,
        n => n,
    };
    let fat_sectors = match le16(b, 22) {
        0 => le32(b, 36) as usize,
        n => n,
    };
    if ![512, 1024, 2048, 4096].contains(&bps)
        || spc == 0
        || !spc.is_power_of_two()
        || reserved == 0
        || fats == 0
        || fat_sectors == 0
    {
        return None;
    }
    let root_sectors = (root_entries * 32).div_ceil(bps);
    let data_sector = reserved + fats * fat_sectors + root_sectors;
    let clusters = total.checked_sub(data_sector)? / spc;
    let kind = if clusters < 4085 {
        Kind::Fat12
    } else if clusters < 65525 {
        Kind::Fat16
    } else {
        Kind::Fat32
    };
    let fsinfo = (kind == Kind::Fat32)
        .then(|| le16(b, 48))
        .filter(|&s| s != 0 && s != 0xFFFF)
        .map(|s| base + s * bps);
    let v = Vol {
        kind,
        cluster_bytes: spc * bps,
        fat_at: base + reserved * bps,
        fat_bytes: fat_sectors * bps,
        fats,
        root_at: base + (reserved + fats * fat_sectors) * bps,
        root_entries,
        root_cluster: if kind == Kind::Fat32 { le32(b, 44) } else { 0 },
        data_at: base + data_sector * bps,
        clusters_end: clusters as u32 + 2,
        fsinfo_at: fsinfo,
    };
    (v.data_at + clusters * v.cluster_bytes <= img.len()).then_some(v)
}

fn mount(img: &[u8]) -> Result<Vol, Error> {
    if img.len() < SECTOR || !img.len().is_multiple_of(SECTOR) {
        return bad("not a card image (not whole 512-byte sectors)");
    }
    // An MBR: the first FAT partition. A boot sector with a BPB is checked
    // first only when no partition entry makes sense.
    if img[510] == 0x55 && img[511] == 0xAA {
        for e in 0..4 {
            let p = 446 + 16 * e;
            let ty = img[p + 4];
            let start = le32(img, p + 8) as usize;
            if matches!(ty, 0x01 | 0x04 | 0x06 | 0x0B | 0x0C | 0x0E)
                && start > 0
                && let Some(v) = bpb(img, start * SECTOR)
            {
                return Ok(v);
            }
        }
    }
    bpb(img, 0).ok_or_else(|| Error(String::from("no FAT volume on the image")))
}

impl Vol {
    fn fat_get(&self, img: &[u8], c: u32) -> u32 {
        let c = c as usize;
        match self.kind {
            Kind::Fat12 => {
                let at = self.fat_at + c + c / 2;
                let v = le16(img, at) as u32;
                if c & 1 == 1 { v >> 4 } else { v & 0xFFF }
            }
            Kind::Fat16 => le16(img, self.fat_at + 2 * c) as u32,
            Kind::Fat32 => le32(img, self.fat_at + 4 * c) & 0x0FFF_FFFF,
        }
    }

    fn fat_set(&self, img: &mut [u8], c: u32, v: u32) {
        let c = c as usize;
        for n in 0..self.fats {
            let fat = self.fat_at + n * self.fat_bytes;
            match self.kind {
                Kind::Fat12 => {
                    let at = fat + c + c / 2;
                    let old = le16(img, at) as u16;
                    let v = (v & 0xFFF) as u16;
                    let new = if c & 1 == 1 {
                        (old & 0x000F) | (v << 4)
                    } else {
                        (old & 0xF000) | v
                    };
                    img[at..at + 2].copy_from_slice(&new.to_le_bytes());
                }
                Kind::Fat16 => {
                    img[fat + 2 * c..fat + 2 * c + 2].copy_from_slice(&(v as u16).to_le_bytes())
                }
                Kind::Fat32 => {
                    let at = fat + 4 * c;
                    let keep = le32(img, at) & 0xF000_0000;
                    img[at..at + 4].copy_from_slice(&(keep | (v & 0x0FFF_FFFF)).to_le_bytes());
                }
            }
        }
    }

    fn eoc(&self) -> u32 {
        match self.kind {
            Kind::Fat12 => 0xFFF,
            Kind::Fat16 => 0xFFFF,
            Kind::Fat32 => 0x0FFF_FFFF,
        }
    }

    fn is_end(&self, v: u32) -> bool {
        v >= self.eoc() - 7 || v < 2
    }

    fn cluster_at(&self, c: u32) -> usize {
        self.data_at + (c as usize - 2) * self.cluster_bytes
    }

    /// The clusters of the chain from `first`.
    fn chain(&self, img: &[u8], first: u32) -> Result<Vec<u32>, Error> {
        let mut out = Vec::new();
        let mut c = first;
        while c >= 2 && c < self.clusters_end {
            if out.len() > self.clusters_end as usize {
                return bad("a cluster chain that loops");
            }
            out.push(c);
            let next = self.fat_get(img, c);
            if self.is_end(next) {
                break;
            }
            c = next;
        }
        Ok(out)
    }

    /// The byte offsets of the root directory's 32-byte slots.
    fn root_slots(&self, img: &[u8]) -> Result<Vec<usize>, Error> {
        Ok(match self.kind {
            Kind::Fat32 => self
                .chain(img, self.root_cluster)?
                .into_iter()
                .flat_map(|c| {
                    let at = self.cluster_at(c);
                    (0..self.cluster_bytes / 32).map(move |i| at + 32 * i)
                })
                .collect(),
            _ => (0..self.root_entries)
                .map(|i| self.root_at + 32 * i)
                .collect(),
        })
    }

    fn free_clusters(&self, img: &[u8], n: usize) -> Result<Vec<u32>, Error> {
        let mut out = Vec::with_capacity(n);
        for c in 2..self.clusters_end {
            if out.len() == n {
                break;
            }
            if self.fat_get(img, c) == 0 {
                out.push(c);
            }
        }
        if out.len() < n {
            return bad("the card is full");
        }
        Ok(out)
    }

    /// Link `cs` into one chain, ended.
    fn link(&self, img: &mut [u8], cs: &[u32]) {
        for (i, &c) in cs.iter().enumerate() {
            let next = cs.get(i + 1).copied().unwrap_or_else(|| self.eoc());
            self.fat_set(img, c, next);
        }
    }

    fn fsinfo_unknown(&self, img: &mut [u8]) {
        if let Some(at) = self.fsinfo_at
            && le32(img, at) == 0x4161_5252
        {
            img[at + 488..at + 496].copy_from_slice(&[0xFF; 8]);
        }
    }
}

/// A directory entry, as found: its slots (long-name ones first), its
/// short name, its fields.
struct Found {
    slots: Vec<usize>,
    name: String,
    short: [u8; 11],
    attr: u8,
    first: u32,
    len: u32,
}

/// Walk the root directory's live entries.
fn entries(img: &[u8], v: &Vol) -> Result<Vec<Found>, Error> {
    let mut out = Vec::new();
    let mut lfn: Vec<(usize, u8, [u16; 13])> = Vec::new();
    for at in v.root_slots(img)? {
        let e = &img[at..at + 32];
        match e[0] {
            0x00 => break,
            0xE5 => {
                lfn.clear();
                continue;
            }
            _ => {}
        }
        let attr = e[11];
        if attr & 0x3F == 0x0F {
            let mut u = [0u16; 13];
            for (i, o) in [1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30]
                .iter()
                .enumerate()
            {
                u[i] = le16(e, *o) as u16;
            }
            if e[0] & 0x40 != 0 {
                lfn.clear();
            }
            lfn.push((at, e[13], u));
            continue;
        }
        let mut short = [0u8; 11];
        short.copy_from_slice(&e[..11]);
        let sum = checksum(&short);
        let long = if !lfn.is_empty() && lfn.iter().all(|(_, s, _)| *s == sum) {
            let mut units: Vec<u16> = Vec::new();
            for (_, _, u) in lfn.iter().rev() {
                units.extend_from_slice(u);
            }
            let end = units
                .iter()
                .position(|&c| c == 0 || c == 0xFFFF)
                .unwrap_or(units.len());
            Some(String::from_utf16_lossy(&units[..end]))
        } else {
            None
        };
        let mut slots: Vec<usize> = if long.is_some() {
            lfn.iter().map(|(a, _, _)| *a).collect()
        } else {
            Vec::new()
        };
        slots.push(at);
        lfn.clear();
        if attr & 0x08 != 0 {
            continue; // the volume label
        }
        let name = long.unwrap_or_else(|| short_text(&short));
        if name == "." || name == ".." {
            continue;
        }
        let first = (le16(e, 20) as u32) << 16 | le16(e, 26) as u32;
        out.push(Found {
            slots,
            name,
            short,
            attr,
            first,
            len: le32(e, 28),
        });
    }
    Ok(out)
}

fn short_text(s: &[u8; 11]) -> String {
    let base = String::from_utf8_lossy(&s[..8]).trim_end().to_string();
    let ext = String::from_utf8_lossy(&s[8..]).trim_end().to_string();
    let base = if s[0] == 0x05 {
        format!("\u{e5}{}", &base[1..])
    } else {
        base
    };
    if ext.is_empty() {
        base
    } else {
        format!("{base}.{ext}")
    }
}

/// The spec's short-name checksum, which each long-name slot carries.
fn checksum(s: &[u8; 11]) -> u8 {
    s.iter()
        .fold(0u8, |sum, &c| sum.rotate_right(1).wrapping_add(c))
}

/// A root-directory path's name: `/unsigned.psbt` or `unsigned.psbt`.
fn leaf(path: &str) -> Result<&str, Error> {
    let p = path.trim_start_matches('/');
    if p.is_empty() || p.contains('/') || p.contains('\\') {
        return bad(format!("{path}: only files in the card's root directory"));
    }
    if p.chars()
        .any(|c| (c as u32) < 0x20 || "\"*:<>?|".contains(c))
        || p.len() > 255
    {
        return bad(format!("{path}: not a FAT file name"));
    }
    Ok(p)
}

/// What is in the root directory.
pub fn list(img: &[u8]) -> Result<Vec<Entry>, Error> {
    let v = mount(img)?;
    Ok(entries(img, &v)?
        .into_iter()
        .map(|f| Entry {
            name: f.name,
            len: if f.attr & 0x10 != 0 { 0 } else { f.len },
            dir: f.attr & 0x10 != 0,
        })
        .collect())
}

fn lookup(img: &[u8], v: &Vol, name: &str) -> Result<Option<Found>, Error> {
    Ok(entries(img, v)?.into_iter().find(|f| {
        f.name.eq_ignore_ascii_case(name) || short_text(&f.short).eq_ignore_ascii_case(name)
    }))
}

/// The contents of the root-directory file `path`.
pub fn read(img: &[u8], path: &str) -> Result<Vec<u8>, Error> {
    let name = leaf(path)?;
    let v = mount(img)?;
    let f = lookup(img, &v, name)?.ok_or_else(|| Error(format!("no file {name} on the card")))?;
    if f.attr & 0x10 != 0 {
        return bad(format!("{name} is a directory"));
    }
    let mut out = Vec::with_capacity(f.len as usize);
    for c in v.chain(img, f.first)? {
        let at = v.cluster_at(c);
        let n = (f.len as usize - out.len()).min(v.cluster_bytes);
        out.extend_from_slice(&img[at..at + n]);
        if out.len() == f.len as usize {
            break;
        }
    }
    if out.len() != f.len as usize {
        return bad(format!(
            "{name}: its cluster chain is shorter than the file"
        ));
    }
    Ok(out)
}

/// Remove the root-directory file `path`.
pub fn remove(img: &mut [u8], path: &str) -> Result<(), Error> {
    let name = leaf(path)?;
    let v = mount(img)?;
    let f = lookup(img, &v, name)?.ok_or_else(|| Error(format!("no file {name} on the card")))?;
    if f.attr & 0x10 != 0 {
        return bad(format!("{name} is a directory"));
    }
    drop_entry(img, &v, &f)
}

fn drop_entry(img: &mut [u8], v: &Vol, f: &Found) -> Result<(), Error> {
    for c in v.chain(img, f.first)? {
        v.fat_set(img, c, 0);
    }
    for &s in &f.slots {
        img[s] = 0xE5;
    }
    v.fsinfo_unknown(img);
    Ok(())
}

/// Whether `name` is an 8.3 name as it would be stored: upper case,
/// characters the spec allows in a short name.
fn plain_short(name: &str) -> Option<[u8; 11]> {
    let (base, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    let ok = |s: &str, n: usize| {
        s.len() <= n
            && s.bytes().all(|c| {
                c.is_ascii_uppercase() || c.is_ascii_digit() || b"!#$%&'()-@^_`{}~".contains(&c)
            })
    };
    if base.is_empty() || !ok(base, 8) || !ok(ext, 3) {
        return None;
    }
    let mut s = [b' '; 11];
    s[..base.len()].copy_from_slice(base.as_bytes());
    s[8..8 + ext.len()].copy_from_slice(ext.as_bytes());
    Some(s)
}

/// A short name for long name `name`: the spec's basis name (upper case,
/// invalid characters as `_`, spaces and periods but the last dropped, six
/// characters and `~N`), `N` the first not taken.
fn short_for(name: &str, taken: &[[u8; 11]]) -> Result<[u8; 11], Error> {
    let clean = |s: &str| -> Vec<u8> {
        s.chars()
            .filter(|c| *c != ' ' && *c != '.')
            .map(|c| {
                let c = c.to_ascii_uppercase();
                if c.is_ascii_uppercase() || c.is_ascii_digit() || "!#$%&'()-@^_`{}~".contains(c) {
                    c as u8
                } else {
                    b'_'
                }
            })
            .collect()
    };
    let (base, ext) = match name.rsplit_once('.') {
        Some((b, e)) if !b.trim_start_matches('.').is_empty() => (clean(b), clean(e)),
        _ => (clean(name), Vec::new()),
    };
    let base = if base.is_empty() {
        b"FILE".to_vec()
    } else {
        base
    };
    for n in 1..1_000_000u32 {
        let tail = format!("~{n}");
        let keep = (8 - tail.len()).min(base.len());
        let mut s = [b' '; 11];
        s[..keep].copy_from_slice(&base[..keep]);
        s[keep..keep + tail.len()].copy_from_slice(tail.as_bytes());
        let e = &ext[..ext.len().min(3)];
        s[8..8 + e.len()].copy_from_slice(e);
        if !taken.contains(&s) {
            return Ok(s);
        }
    }
    bad("no short name left")
}

/// Write `data` as the root-directory file `path`, replacing one of that
/// name.
pub fn write(img: &mut [u8], path: &str, data: &[u8]) -> Result<(), Error> {
    let name = leaf(path)?;
    if u32::try_from(data.len()).is_err() {
        return bad("a FAT file holds less than 4 GiB");
    }
    let v = mount(img)?;
    if let Some(f) = lookup(img, &v, name)? {
        if f.attr & 0x10 != 0 {
            return bad(format!("{name} is a directory"));
        }
        drop_entry(img, &v, &f)?;
    }
    let taken: Vec<[u8; 11]> = entries(img, &v)?.iter().map(|f| f.short).collect();
    let (short, units) = match plain_short(name) {
        Some(s) if !taken.contains(&s) => (s, None),
        _ => {
            let u: Vec<u16> = name.encode_utf16().collect();
            (short_for(name, &taken)?, Some(u))
        }
    };
    let lfn_slots = units.as_ref().map_or(0, |u| u.len().div_ceil(13));
    // The data first: if the card is full, nothing else changes.
    let clusters = v.free_clusters(img, data.len().div_ceil(v.cluster_bytes))?;
    for (i, &c) in clusters.iter().enumerate() {
        let at = v.cluster_at(c);
        let chunk = &data[i * v.cluster_bytes..data.len().min((i + 1) * v.cluster_bytes)];
        img[at..at + v.cluster_bytes].fill(0);
        img[at..at + chunk.len()].copy_from_slice(chunk);
    }
    v.link(img, &clusters);
    let slots = match free_run(img, &v, lfn_slots + 1)? {
        Some(s) => s,
        None => {
            // Undo the data's clusters before giving up.
            for &c in &clusters {
                v.fat_set(img, c, 0);
            }
            return bad("the card's root directory is full");
        }
    };
    let sum = checksum(&short);
    if let Some(u) = &units {
        for (k, &at) in slots[..lfn_slots].iter().enumerate() {
            // The last part of the name goes in the first slot.
            let part = lfn_slots - 1 - k;
            let e = &mut img[at..at + 32];
            e.fill(0);
            e[0] = (part as u8 + 1) | if k == 0 { 0x40 } else { 0 };
            e[11] = 0x0F;
            e[13] = sum;
            for (i, o) in [1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30]
                .iter()
                .enumerate()
            {
                let n = part * 13 + i;
                let c = match n.cmp(&u.len()) {
                    core::cmp::Ordering::Less => u[n],
                    core::cmp::Ordering::Equal => 0,
                    core::cmp::Ordering::Greater => 0xFFFF,
                };
                e[*o..*o + 2].copy_from_slice(&c.to_le_bytes());
            }
        }
    }
    let at = slots[lfn_slots];
    let first = clusters.first().copied().unwrap_or(0);
    let e = &mut img[at..at + 32];
    e.fill(0);
    e[..11].copy_from_slice(&short);
    e[11] = 0x20; // archive
    for o in [14, 22] {
        e[o..o + 2].copy_from_slice(&TIME.to_le_bytes());
    }
    for o in [16, 18, 24] {
        e[o..o + 2].copy_from_slice(&DATE.to_le_bytes());
    }
    e[20..22].copy_from_slice(&((first >> 16) as u16).to_le_bytes());
    e[26..28].copy_from_slice(&(first as u16).to_le_bytes());
    e[28..32].copy_from_slice(&(data.len() as u32).to_le_bytes());
    v.fsinfo_unknown(img);
    Ok(())
}

/// `n` consecutive free slots of the root directory (growing a FAT32 root
/// by a cluster when it has none), or `None`.
fn free_run(img: &mut [u8], v: &Vol, n: usize) -> Result<Option<Vec<usize>>, Error> {
    for _ in 0..2 {
        let slots = v.root_slots(img)?;
        let mut run: Vec<usize> = Vec::new();
        for (i, &at) in slots.iter().enumerate() {
            if img[at] == 0x00 {
                // The end marker: everything after it is free too.
                let rest: Vec<usize> = slots[i..].to_vec();
                run.extend(rest);
                break;
            }
            if img[at] == 0xE5 {
                run.push(at);
                if run.len() >= n {
                    break;
                }
            } else {
                run.clear();
            }
        }
        if run.len() >= n {
            run.truncate(n);
            return Ok(Some(run));
        }
        if v.kind != Kind::Fat32 {
            return Ok(None);
        }
        let chain = v.chain(img, v.root_cluster)?;
        let Ok(new) = v.free_clusters(img, 1) else {
            return Ok(None);
        };
        let at = v.cluster_at(new[0]);
        img[at..at + v.cluster_bytes].fill(0);
        let mut all = chain;
        all.push(new[0]);
        v.link(img, &all);
    }
    Ok(None)
}

/// A blank card of `bytes` (rounded down to whole sectors): an MBR, one
/// FAT16 partition, labelled `label` (up to 11 characters, upper-cased;
/// empty for none).
pub fn format(bytes: usize, label: &str) -> Result<Vec<u8>, Error> {
    let sectors = bytes / SECTOR;
    let start = if sectors >= 32768 { 2048 } else { 63 };
    let part = sectors.saturating_sub(start);
    // The spec's FAT16 cluster sizes, by volume size in sectors.
    let spc = match part {
        0..=8400 => return bad(format!("{bytes} bytes is too small for a FAT16 card")),
        8401..=32680 => 2,
        32681..=262_144 => 4,
        262_145..=524_288 => 8,
        524_289..=1_048_576 => 16,
        1_048_577..=2_097_152 => 32,
        2_097_153..=4_194_304 => 64,
        _ => return bad(format!("{bytes} bytes is too big for a FAT16 card")),
    };
    let reserved = 1usize;
    let fats = 2usize;
    let root_entries = 512usize;
    let root_sectors = root_entries * 32 / SECTOR;
    // The spec's FATSz computation.
    let t1 = part - (reserved + root_sectors);
    let t2 = 256 * spc + fats;
    let fat_sectors = t1.div_ceil(t2);
    let mut img = vec![0u8; sectors * SECTOR];
    // The MBR: one primary partition, LBA addressed, CHS "use LBA".
    let ty = if part < 65536 { 0x04 } else { 0x06 };
    let e = &mut img[446..462];
    e[1..4].copy_from_slice(&[0xFE, 0xFF, 0xFF]);
    e[4] = ty;
    e[5..8].copy_from_slice(&[0xFE, 0xFF, 0xFF]);
    e[8..12].copy_from_slice(&(start as u32).to_le_bytes());
    e[12..16].copy_from_slice(&(part as u32).to_le_bytes());
    img[510] = 0x55;
    img[511] = 0xAA;
    // The boot sector.
    let base = start * SECTOR;
    let b = &mut img[base..base + SECTOR];
    b[..3].copy_from_slice(&[0xEB, 0x3C, 0x90]);
    b[3..11].copy_from_slice(b"WLTEMU  ");
    b[11..13].copy_from_slice(&(SECTOR as u16).to_le_bytes());
    b[13] = spc as u8;
    b[14..16].copy_from_slice(&(reserved as u16).to_le_bytes());
    b[16] = fats as u8;
    b[17..19].copy_from_slice(&(root_entries as u16).to_le_bytes());
    if part < 65536 {
        b[19..21].copy_from_slice(&(part as u16).to_le_bytes());
    } else {
        b[32..36].copy_from_slice(&(part as u32).to_le_bytes());
    }
    b[21] = 0xF8;
    b[22..24].copy_from_slice(&(fat_sectors as u16).to_le_bytes());
    b[24..26].copy_from_slice(&63u16.to_le_bytes());
    b[26..28].copy_from_slice(&255u16.to_le_bytes());
    b[28..32].copy_from_slice(&(start as u32).to_le_bytes());
    b[36] = 0x80;
    b[38] = 0x29;
    b[39..43].copy_from_slice(&VOLUME_ID.to_le_bytes());
    let mut l = *b"NO NAME    ";
    if !label.is_empty() {
        l = *b"           ";
        for (d, s) in l.iter_mut().zip(label.bytes().filter(u8::is_ascii_graphic)) {
            *d = s.to_ascii_uppercase();
        }
    }
    b[43..54].copy_from_slice(&l);
    b[54..62].copy_from_slice(b"FAT16   ");
    b[510] = 0x55;
    b[511] = 0xAA;
    // Both FATs: the media descriptor and end-of-chain in entries 0 and 1.
    for n in 0..fats {
        let at = base + (reserved + n * fat_sectors) * SECTOR;
        img[at..at + 4].copy_from_slice(&[0xF8, 0xFF, 0xFF, 0xFF]);
    }
    if !label.is_empty() {
        let at = base + (reserved + fats * fat_sectors) * SECTOR;
        img[at..at + 11].copy_from_slice(&l);
        img[at + 11] = 0x08;
        img[at + 22..at + 24].copy_from_slice(&TIME.to_le_bytes());
        img[at + 24..at + 26].copy_from_slice(&DATE.to_le_bytes());
    }
    Ok(img)
}

/// Whether `name` matches `pattern` (`*` any run, `?` any one character,
/// letters without case): [`crate::fat`]'s rule, for globs.
pub fn matches(pattern: &str, name: &str) -> bool {
    fn go(p: &[char], n: &[char]) -> bool {
        match (p.first(), n.first()) {
            (None, None) => true,
            (Some('*'), _) => go(&p[1..], n) || (!n.is_empty() && go(p, &n[1..])),
            (Some('?'), Some(_)) => go(&p[1..], &n[1..]),
            (Some(a), Some(b)) if a.eq_ignore_ascii_case(b) => go(&p[1..], &n[1..]),
            _ => false,
        }
    }
    let p: Vec<char> = pattern.chars().collect();
    let n: Vec<char> = name.chars().collect();
    go(&p, &n)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARD: usize = 32 << 20;

    #[test]
    fn a_blank_card_and_files_on_it() {
        let mut img = format(CARD, "").unwrap();
        assert_eq!(img.len(), CARD);
        assert_eq!(img[446 + 4], 0x04);
        assert!(list(&img).unwrap().is_empty());
        let psbt: Vec<u8> = (0..5000u32).map(|i| (i * 7) as u8).collect();
        write(&mut img, "unsigned.psbt", &psbt).unwrap();
        write(&mut img, "README.TXT", b"hello").unwrap();
        write(&mut img, "empty", b"").unwrap();
        assert_eq!(read(&img, "/unsigned.psbt").unwrap(), psbt);
        assert_eq!(
            read(&img, "UNSIGNED.PSBT").unwrap(),
            psbt,
            "names fold case"
        );
        let mut names: Vec<(String, u32)> = list(&img)
            .unwrap()
            .into_iter()
            .map(|e| (e.name, e.len))
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                ("README.TXT".into(), 5),
                ("empty".into(), 0),
                ("unsigned.psbt".into(), 5000)
            ]
        );
        // Replaced, shorter; removed.
        write(&mut img, "unsigned.psbt", b"short").unwrap();
        assert_eq!(read(&img, "unsigned.psbt").unwrap(), b"short");
        remove(&mut img, "README.TXT").unwrap();
        assert!(read(&img, "README.TXT").is_err());
        // Two long names with the same basis get different short names.
        write(&mut img, "unsigned-part.psbt", b"a").unwrap();
        write(&mut img, "unsigned-part-signed.psbt", b"b").unwrap();
        assert_eq!(read(&img, "unsigned-part.psbt").unwrap(), b"a");
        assert_eq!(read(&img, "unsigned-part-signed.psbt").unwrap(), b"b");
        // The same calls make the same bytes.
        let mut again = format(CARD, "").unwrap();
        write(&mut again, "unsigned.psbt", &psbt).unwrap();
        write(&mut again, "README.TXT", b"hello").unwrap();
        write(&mut again, "empty", b"").unwrap();
        write(&mut again, "unsigned.psbt", b"short").unwrap();
        remove(&mut again, "README.TXT").unwrap();
        write(&mut again, "unsigned-part.psbt", b"a").unwrap();
        write(&mut again, "unsigned-part-signed.psbt", b"b").unwrap();
        assert_eq!(img, again);
        assert!(write(&mut img, "a/b", b"x").is_err());
        assert!(read(&[0u8; 4096], "a").is_err());
        assert!(matches("*-signed.psbt", "x-SIGNED.psbt"));
    }

    #[test]
    fn a_full_root_and_a_full_card_are_refused() {
        let mut img = format(5 << 20, "").unwrap();
        assert!(write(&mut img, "big.bin", &vec![1u8; 6 << 20]).is_err());
        assert!(list(&img).unwrap().is_empty(), "nothing changed");
        for i in 0..600 {
            if write(&mut img, &format!("F{i}.TXT"), b"x").is_err() {
                assert_eq!(i, 512, "a 512-entry root");
                assert_eq!(list(&img).unwrap().len(), 512);
                return;
            }
        }
        panic!("600 files in a 512-entry root");
    }

    /// A 40 MiB whole-device FAT32 volume of 512-byte clusters, made by
    /// fstool.
    #[cfg(feature = "fat")]
    fn fat32() -> Vec<u8> {
        use fstool::fs::fat::{FatKind, FormatOpts, Volume};
        struct Ram<'a>(&'a mut [u8]);
        impl fstool::device::SectorDriver for Ram<'_> {
            type Error = ();
            fn sector_size(&self) -> u32 {
                512
            }
            fn sector_count(&self) -> u64 {
                (self.0.len() / 512) as u64
            }
            fn read_sectors(&mut self, lba: u64, buf: &mut [u8]) -> Result<(), ()> {
                let at = lba as usize * 512;
                buf.copy_from_slice(&self.0[at..at + buf.len()]);
                Ok(())
            }
            fn write_sectors(&mut self, lba: u64, buf: &[u8]) -> Result<(), ()> {
                let at = lba as usize * 512;
                self.0[at..at + buf.len()].copy_from_slice(buf);
                Ok(())
            }
        }
        let mut img = vec![0u8; 40 << 20];
        let mut o = FormatOpts::default();
        o.kind = Some(FatKind::Fat32);
        o.cluster_size = Some(512);
        let v = Volume::<Ram<'_>, 512>::format(Ram(&mut img), &o).unwrap();
        assert_eq!(v.kind(), FatKind::Fat32);
        v.unmount().unwrap();
        img
    }

    /// fstool (the CLI's `wltemu::fat`) reads what this writes, and this
    /// reads what fstool writes, FAT32 included.
    #[cfg(feature = "fat")]
    #[test]
    fn fstool_agrees() {
        let mut img = format(CARD, "wltemu").unwrap();
        let data: Vec<u8> = (0..9000u32).map(|i| (i * 13) as u8).collect();
        write(&mut img, "unsigned.psbt", &data).unwrap();
        write(&mut img, "NOTE.TXT", b"hi").unwrap();
        assert_eq!(crate::fat::read(&img, "unsigned.psbt").unwrap(), data);
        assert_eq!(crate::fat::read(&img, "NOTE.TXT").unwrap(), b"hi");
        crate::fat::write(&mut img, "unsigned-signed.psbt", b"signed").unwrap();
        assert_eq!(read(&img, "unsigned-signed.psbt").unwrap(), b"signed");
        for big in [
            crate::fat::format(300 << 20, "").unwrap(),
            crate::fat::format(CARD, "").unwrap(),
        ] {
            let mut big = big;
            crate::fat::write(&mut big, "from-fstool.psbt", &data).unwrap();
            assert_eq!(read(&big, "from-fstool.psbt").unwrap(), data);
            write(&mut big, "from-fatlite.psbt", &data).unwrap();
            assert_eq!(crate::fat::read(&big, "from-fatlite.psbt").unwrap(), data);
            remove(&mut big, "from-fstool.psbt").unwrap();
            let names: Vec<String> = crate::fat::list(&big, "/")
                .unwrap()
                .into_iter()
                .map(|e| e.name)
                .collect();
            assert_eq!(names, ["from-fatlite.psbt"]);
        }
        // A FAT32 volume of 512-byte clusters (whole-device, as fstool
        // makes one): its root grows a cluster at a time.
        let mut big = fat32();
        for i in 0..200 {
            write(&mut big, &format!("a long file name {i}.psbt"), &[i as u8])
                .unwrap_or_else(|e| panic!("file {i}: {e}"));
        }
        crate::fat::write(&mut big, "from-fstool.psbt", &data).unwrap();
        assert_eq!(read(&big, "from-fstool.psbt").unwrap(), data);
        assert_eq!(crate::fat::list(&big, "/").unwrap().len(), 201);
        assert_eq!(
            crate::fat::read(&big, "a long file name 150.psbt").unwrap(),
            [150]
        );
        assert_eq!(read(&big, "a long file name 199.psbt").unwrap(), [199]);
    }
}

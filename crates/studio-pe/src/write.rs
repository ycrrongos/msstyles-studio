//! Pure-Rust PE `.rsrc` section rebuilder for cross-platform `.msstyles` editing.
//!
//! Preserves the original PE headers and all non-`.rsrc` sections untouched,
//! rebuilds the three-level resource directory tree (Type -> Name -> Language),
//! clears any stale Authenticode signature directory, updates `SizeOfImage`,
//! and recalculates the PE checksum.

use std::collections::BTreeMap;

use crate::{pe_checksum, PeError, ResId, Resource, ResourceSet};

fn u16_at(d: &[u8], off: usize, what: &'static str) -> Result<u16, PeError> {
    d.get(off..off + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .ok_or(PeError::Truncated(what))
}

fn u32_at(d: &[u8], off: usize, what: &'static str) -> Result<u32, PeError> {
    d.get(off..off + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or(PeError::Truncated(what))
}

fn put_u16(d: &mut [u8], off: usize, v: u16) {
    d[off..off + 2].copy_from_slice(&v.to_le_bytes());
}

fn put_u32(d: &mut [u8], off: usize, v: u32) {
    d[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn align_up(val: u32, align: u32) -> u32 {
    if align <= 1 {
        return val;
    }
    let rem = val % align;
    if rem == 0 {
        val
    } else {
        val.saturating_add(align - rem)
    }
}

fn align_up_usize(val: usize, align: usize) -> usize {
    if align <= 1 {
        return val;
    }
    let rem = val % align;
    if rem == 0 {
        val
    } else {
        val + (align - rem)
    }
}

/// Wrapper implementing `Ord` using PE resource directory ordering.
#[derive(Clone, Debug, PartialEq, Eq)]
struct DirKey(ResId);

impl Ord for DirKey {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.directory_cmp(&other.0)
    }
}

impl PartialOrd for DirKey {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Builds the binary payload of a `.rsrc` section for `resources` rooted at `rsrc_va`.
fn build_rsrc_section(resources: &ResourceSet, rsrc_va: u32) -> Result<Vec<u8>, PeError> {
    // Group resources into Type -> Name -> Lang -> &Resource in PE directory order.
    let mut tree: BTreeMap<DirKey, BTreeMap<DirKey, BTreeMap<u16, &Resource>>> = BTreeMap::new();
    for res in &resources.resources {
        tree.entry(DirKey(res.kind.clone()))
            .or_default()
            .entry(DirKey(res.name.clone()))
            .or_default()
            .insert(res.lang, res);
    }

    // 1. Compute directory table layout:
    //    - Root directory (level 0)
    //    - All level-1 (Name) directories
    //    - All level-2 (Language) directories
    //    - All IMAGE_RESOURCE_DATA_ENTRY (16 bytes each)
    //    - UTF-16LE string table (2-byte aligned)
    //    - Resource data blobs (4-byte aligned)
    let root_entries = tree.len();
    let mut cursor = 16 + root_entries * 8;

    let mut level1_offsets: Vec<usize> = Vec::with_capacity(tree.len());
    for names in tree.values() {
        level1_offsets.push(cursor);
        cursor += 16 + names.len() * 8;
    }

    let mut level2_offsets: Vec<usize> = Vec::new();
    let mut leaf_count = 0usize;
    for names in tree.values() {
        for langs in names.values() {
            level2_offsets.push(cursor);
            cursor += 16 + langs.len() * 8;
            leaf_count += langs.len();
        }
    }

    let data_entries_start = cursor;
    cursor += leaf_count * 16;

    // Build deduplicated UTF-16LE string table for all named Type/Name entries.
    let strings_start = align_up_usize(cursor, 2);
    let mut string_offsets: BTreeMap<String, usize> = BTreeMap::new();
    let mut string_buf: Vec<u8> = Vec::new();

    let mut intern = |s: &str| -> Result<usize, PeError> {
        if let Some(&off) = string_offsets.get(s) {
            return Ok(off);
        }
        let units: Vec<u16> = s.encode_utf16().collect();
        if units.len() > u16::MAX as usize {
            return Err(PeError::Malformed(format!(
                "resource name too long ({} UTF-16 units)",
                units.len()
            )));
        }
        let off = strings_start + string_buf.len();
        string_buf.extend_from_slice(&(units.len() as u16).to_le_bytes());
        for u in units {
            string_buf.extend_from_slice(&u.to_le_bytes());
        }
        string_offsets.insert(s.to_owned(), off);
        Ok(off)
    };

    for (kind, names) in &tree {
        if let ResId::Name(s) = &kind.0 {
            intern(s)?;
        }
        for name in names.keys() {
            if let ResId::Name(s) = &name.0 {
                intern(s)?;
            }
        }
    }

    let payloads_start = align_up_usize(strings_start + string_buf.len(), 4);

    // Pre-calculate total section size.
    let mut total_size = payloads_start;
    for names in tree.values() {
        for langs in names.values() {
            for res in langs.values() {
                total_size = align_up_usize(total_size, 4);
                total_size += res.data.len();
            }
        }
    }

    if total_size > u32::MAX as usize {
        return Err(PeError::Malformed(
            "rebuilt .rsrc section exceeds 4 GiB".into(),
        ));
    }

    let mut out = vec![0u8; total_size];

    let write_dir_header = |buf: &mut [u8], off: usize, named: usize, ids: usize| {
        // Characteristics(4), TimeDateStamp(4), Major(2), Minor(2) are 0.
        put_u16(buf, off + 12, named as u16);
        put_u16(buf, off + 14, ids as u16);
    };

    let encode_id = |id: &ResId| -> u32 {
        match id {
            ResId::Name(s) => 0x8000_0000 | (string_offsets[s] as u32),
            ResId::Id(v) => *v as u32,
        }
    };

    // Write Level 0 (Root) directory.
    let root_named = tree.keys().filter(|k| k.0.as_name().is_some()).count();
    let root_ids = tree.len() - root_named;
    write_dir_header(&mut out, 0, root_named, root_ids);
    for (i, (kind, _)) in tree.iter().enumerate() {
        let e = 16 + i * 8;
        put_u32(&mut out, e, encode_id(&kind.0));
        put_u32(&mut out, e + 4, 0x8000_0000 | (level1_offsets[i] as u32));
    }

    // Write Level 1, Level 2, Data Entries, and Payloads.
    let mut l2_idx = 0usize;
    let mut de_idx = 0usize;
    let mut payload_cursor = payloads_start;

    for (l1_idx, names) in tree.values().enumerate() {
        let l1_off = level1_offsets[l1_idx];
        let l1_named = names.keys().filter(|k| k.0.as_name().is_some()).count();
        let l1_ids = names.len() - l1_named;
        write_dir_header(&mut out, l1_off, l1_named, l1_ids);

        for (j, (name, langs)) in names.iter().enumerate() {
            let l2_off = level2_offsets[l2_idx];
            l2_idx += 1;

            let e1 = l1_off + 16 + j * 8;
            put_u32(&mut out, e1, encode_id(&name.0));
            put_u32(&mut out, e1 + 4, 0x8000_0000 | (l2_off as u32));

            write_dir_header(&mut out, l2_off, 0, langs.len());
            for (k, (&lang, res)) in langs.iter().enumerate() {
                let de_off = data_entries_start + de_idx * 16;
                de_idx += 1;

                let e2 = l2_off + 16 + k * 8;
                put_u32(&mut out, e2, lang as u32);
                put_u32(&mut out, e2 + 4, de_off as u32);

                payload_cursor = align_up_usize(payload_cursor, 4);
                let data_rva = rsrc_va
                    .checked_add(payload_cursor as u32)
                    .ok_or_else(|| PeError::Malformed("resource RVA overflow".into()))?;
                put_u32(&mut out, de_off, data_rva);
                put_u32(&mut out, de_off + 4, res.data.len() as u32);
                put_u32(&mut out, de_off + 8, res.codepage);
                put_u32(&mut out, de_off + 12, 0);

                out[payload_cursor..payload_cursor + res.data.len()].copy_from_slice(&res.data);
                payload_cursor += res.data.len();
            }
        }
    }

    // Write UTF-16LE string table.
    out[strings_start..strings_start + string_buf.len()].copy_from_slice(&string_buf);

    Ok(out)
}

#[derive(Clone)]
struct RawSection {
    header_off: usize,
    name: String,
    vsize: u32,
    va: u32,
    raw_size: u32,
    raw_ptr: u32,
}

/// Rebuilds a PE image's `.rsrc` section with `resources`, returning the new
/// PE file bytes. Works cross-platform on both PE32 and PE32+ images.
pub fn write_resources(original: &[u8], resources: &ResourceSet) -> Result<Vec<u8>, PeError> {
    if original.len() < 0x40 || &original[0..2] != b"MZ" {
        return Err(PeError::NotPe("missing MZ header"));
    }
    let pe = u32_at(original, 0x3c, "e_lfanew")? as usize;
    if original.get(pe..pe + 4) != Some(b"PE\0\0".as_slice()) {
        return Err(PeError::NotPe("missing PE signature"));
    }
    let coff = pe + 4;
    let nsections = u16_at(original, coff + 2, "section count")? as usize;
    let opt_size = u16_at(original, coff + 16, "optional header size")? as usize;
    let opt = coff + 20;
    let magic = u16_at(original, opt, "optional header magic")?;
    let is_pe32_plus = match magic {
        0x10b => false,
        0x20b => true,
        _ => return Err(PeError::NotPe("unknown optional header magic")),
    };
    let section_align = u32_at(original, opt + 32, "section alignment")?.max(0x1000);
    let file_align = u32_at(original, opt + 36, "file alignment")?.max(0x200);
    let checksum_offset = opt + 64;
    let dd = opt + if is_pe32_plus { 112 } else { 96 };
    let ndirs = u32_at(original, dd - 4, "data directory count")? as usize;
    if ndirs <= 2 {
        return Err(PeError::Malformed(
            "PE image has no resource data directory".into(),
        ));
    }
    let orig_rsrc_rva = u32_at(original, dd + 16, "resource dir")?;

    let sh = opt + opt_size;
    let mut sections = Vec::with_capacity(nsections);
    for i in 0..nsections {
        let s = sh + 40 * i;
        let name_bytes = original
            .get(s..s + 8)
            .ok_or(PeError::Truncated("section table"))?;
        let name: String = name_bytes
            .iter()
            .take_while(|&&b| b != 0)
            .map(|&b| b as char)
            .collect();
        sections.push(RawSection {
            header_off: s,
            name,
            vsize: u32_at(original, s + 8, "section")?,
            va: u32_at(original, s + 12, "section")?,
            raw_size: u32_at(original, s + 16, "section")?,
            raw_ptr: u32_at(original, s + 20, "section")?,
        });
    }

    // Locate the `.rsrc` section (prefer the section containing orig_rsrc_rva,
    // falling back to a section named ".rsrc").
    let rsrc_idx = sections
        .iter()
        .position(|s| {
            orig_rsrc_rva != 0 && {
                let span = s.vsize.max(s.raw_size);
                orig_rsrc_rva >= s.va && orig_rsrc_rva < s.va.saturating_add(span)
            }
        })
        .or_else(|| sections.iter().position(|s| s.name == ".rsrc"))
        .ok_or_else(|| PeError::Malformed("PE image has no .rsrc section".into()))?;

    let headers_end = u32_at(original, opt + 60, "size of headers")? as usize;
    if headers_end > original.len() {
        return Err(PeError::Truncated("PE headers"));
    }

    // Determine whether `.rsrc` is the last section in virtual address space.
    let rsrc_orig = &sections[rsrc_idx];
    let other_max_va_end = sections
        .iter()
        .enumerate()
        .filter(|&(i, _)| i != rsrc_idx)
        .map(|(_, s)| {
            let span = s.vsize.max(s.raw_size).max(1);
            align_up(s.va.saturating_add(span), section_align)
        })
        .max()
        .unwrap_or(section_align);

    // Keep original VA when `.rsrc` is already at or past all other sections;
    // otherwise place it cleanly after all other sections so RVAs never overlap.
    let new_rsrc_va = if rsrc_orig.va >= other_max_va_end {
        rsrc_orig.va
    } else {
        other_max_va_end
    };

    let rsrc_bytes = build_rsrc_section(resources, new_rsrc_va)?;
    let new_rsrc_vsize = rsrc_bytes.len() as u32;
    let new_rsrc_raw_size = align_up(new_rsrc_vsize, file_align);

    // Reconstruct the output file: copy headers + all non-`.rsrc` sections at
    // their original file offsets, then place `.rsrc` at its original offset if
    // it was last on disk or right after all other sections otherwise.
    let other_max_raw_end = sections
        .iter()
        .enumerate()
        .filter(|&(i, _)| i != rsrc_idx)
        .map(|(_, s)| {
            if s.raw_size > 0 {
                s.raw_ptr.saturating_add(s.raw_size)
            } else {
                0
            }
        })
        .max()
        .unwrap_or(headers_end as u32)
        .max(headers_end as u32);

    let new_rsrc_raw_ptr = if rsrc_orig.raw_ptr >= other_max_raw_end && rsrc_orig.raw_ptr > 0 {
        rsrc_orig.raw_ptr
    } else {
        align_up(other_max_raw_end, file_align)
    };

    let total_file_len = (new_rsrc_raw_ptr as usize)
        .checked_add(new_rsrc_raw_size as usize)
        .ok_or_else(|| PeError::Malformed("output PE size overflow".into()))?;

    let mut out = vec![0u8; total_file_len];
    // Copy PE headers.
    out[..headers_end].copy_from_slice(&original[..headers_end]);

    // Copy all non-`.rsrc` sections verbatim.
    for (i, s) in sections.iter().enumerate() {
        if i == rsrc_idx || s.raw_size == 0 {
            continue;
        }
        let src_start = s.raw_ptr as usize;
        let src_end = src_start + s.raw_size as usize;
        let slice = original
            .get(src_start..src_end)
            .ok_or(PeError::Truncated("section raw data"))?;
        out[src_start..src_end].copy_from_slice(slice);
    }

    // Write rebuilt `.rsrc` payload.
    let rsrc_start = new_rsrc_raw_ptr as usize;
    out[rsrc_start..rsrc_start + rsrc_bytes.len()].copy_from_slice(&rsrc_bytes);

    // Patch `.rsrc` section header.
    let rh = sections[rsrc_idx].header_off;
    put_u32(&mut out, rh + 8, new_rsrc_vsize);
    put_u32(&mut out, rh + 12, new_rsrc_va);
    put_u32(&mut out, rh + 16, new_rsrc_raw_size);
    put_u32(&mut out, rh + 20, new_rsrc_raw_ptr);

    // Patch Resource Data Directory (index 2).
    put_u32(&mut out, dd + 16, new_rsrc_va);
    put_u32(&mut out, dd + 20, new_rsrc_vsize);

    // Clear Security Data Directory (index 4) because modifying resources
    // invalidates any previous Authenticode signature.
    if ndirs > 4 {
        put_u32(&mut out, dd + 32, 0);
        put_u32(&mut out, dd + 36, 0);
    }

    // Patch SizeOfImage (`opt + 56`).
    let new_rsrc_va_end = align_up(
        new_rsrc_va.saturating_add(new_rsrc_vsize.max(1)),
        section_align,
    );
    let new_size_of_image = other_max_va_end.max(new_rsrc_va_end);
    put_u32(&mut out, opt + 56, new_size_of_image);

    // Recompute PE checksum.
    put_u32(&mut out, checksum_offset, 0);
    let csum = pe_checksum(&out, checksum_offset);
    put_u32(&mut out, checksum_offset, csum);

    Ok(out)
}

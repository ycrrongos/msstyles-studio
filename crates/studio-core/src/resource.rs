//! Cross-platform PE resource writer.
//!
//! Uses `studio_pe::write_resources` to rebuild the `.rsrc` section in pure
//! Rust, so saving `.msstyles` files works identically on Windows, Linux, and
//! macOS. Untouched sections and headers stay preserved, any stale Authenticode
//! signature directory is cleared, `SizeOfImage` and PE checksum are updated,
//! and writes are performed atomically via a temporary sibling file.

use std::path::Path;

use studio_pe::ResId;

#[derive(Clone, Copy, Debug)]
pub enum ResourceName<'a> {
    /// MAKEINTRESOURCE ordinal (images, streams).
    Id(u16),
    /// Named resource, e.g. `VARIANT/NORMAL`.
    Named(&'a str),
}

impl ResourceName<'_> {
    fn to_res_id(self) -> ResId {
        match self {
            ResourceName::Id(id) => ResId::Id(id),
            ResourceName::Named(name) => ResId::name(name),
        }
    }
}

/// One resource replacement in a batch write.
#[derive(Clone, Debug)]
pub struct ResourcePatch<'a> {
    pub kind: &'a str,
    pub name: ResourceName<'a>,
    pub lang: u16,
    pub data: &'a [u8],
}

/// Creates `<file>.msstyles.bak` once, so repeated saves keep the original.
pub fn backup_once(path: &Path) -> Result<(), String> {
    let backup = path.with_extension("msstyles.bak");
    if !backup.exists() {
        std::fs::copy(path, &backup).map_err(|e| format!("备份失败：{e}"))?;
    }
    Ok(())
}

/// Replaces a single resource in the PE file at `path`.
pub fn write(
    path: &Path,
    kind: &str,
    name: ResourceName<'_>,
    lang: u16,
    data: &[u8],
) -> Result<(), String> {
    write_batch(
        path,
        &[ResourcePatch {
            kind,
            name,
            lang,
            data,
        }],
    )
}

/// Replaces multiple resources in a single atomic PE `.rsrc` rebuild.
pub fn write_batch(path: &Path, patches: &[ResourcePatch<'_>]) -> Result<(), String> {
    let original = std::fs::read(path).map_err(|e| format!("无法读取文件：{e}"))?;
    let mut set = studio_pe::read_resources(&original).map_err(|e| format!("读取 PE 资源失败：{e}"))?;

    for patch in patches {
        let kind_id = ResId::name(patch.kind);
        let name_id = patch.name.to_res_id();
        // Preserve original codepage if the resource already existed.
        let codepage = set
            .get_lang(&kind_id, &name_id, patch.lang)
            .or_else(|| set.get(&kind_id, &name_id))
            .map(|r| r.codepage)
            .unwrap_or(0);
        set.set(studio_pe::Resource {
            kind: kind_id,
            name: name_id,
            lang: patch.lang,
            codepage,
            data: patch.data.to_vec(),
        });
    }

    let rebuilt = studio_pe::write_resources(&original, &set)
        .map_err(|e| format!("重建 PE 资源段失败：{e}"))?;

    // Write atomically via a temporary file in the same directory so a failed
    // write can never truncate or corrupt the target theme.
    let tmp = tmp_path_for(path);
    std::fs::write(&tmp, &rebuilt).map_err(|e| format!("写入临时文件失败：{e}"))?;
    if let Err(err) = std::fs::rename(&tmp, path) {
        // Fallback for platforms/filesystems where rename over existing fails.
        if let Err(copy_err) = std::fs::write(path, &rebuilt) {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("写入目标文件失败：{err} / {copy_err}"));
        }
        let _ = std::fs::remove_file(&tmp);
    }
    Ok(())
}

fn tmp_path_for(path: &Path) -> std::path::PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(format!(".tmp.{}", std::process::id()));
    std::path::PathBuf::from(os)
}

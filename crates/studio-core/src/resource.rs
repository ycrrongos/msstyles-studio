//! Generic PE resource writer.
//!
//! Both the image editor and the property editor save by replacing exactly one
//! resource with `BeginUpdateResource` / `UpdateResource` / `EndUpdateResource`.
//! Everything else in the file stays byte-for-byte identical, and the first
//! write creates a `.msstyles.bak` next to the original.

use std::path::Path;

#[derive(Clone, Copy, Debug)]
pub enum ResourceName<'a> {
    /// MAKEINTRESOURCE ordinal (images, streams).
    Id(u16),
    /// Named resource, e.g. `VARIANT/NORMAL`.
    Named(&'a str),
}

/// Creates `<file>.msstyles.bak` once, so repeated saves keep the original.
pub fn backup_once(path: &Path) -> Result<(), String> {
    let backup = path.with_extension("msstyles.bak");
    if !backup.exists() {
        std::fs::copy(path, &backup).map_err(|e| format!("备份失败：{e}"))?;
    }
    Ok(())
}

#[cfg(windows)]
pub fn write(
    path: &Path,
    kind: &str,
    name: ResourceName<'_>,
    lang: u16,
    data: &[u8],
) -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn BeginUpdateResourceW(file_name: *const u16, delete_existing: i32) -> *mut core::ffi::c_void;
        fn UpdateResourceW(
            handle: *mut core::ffi::c_void,
            kind: *const u16,
            name: *const u16,
            language: u16,
            data: *const core::ffi::c_void,
            size: u32,
        ) -> i32;
        fn EndUpdateResourceW(handle: *mut core::ffi::c_void, discard: i32) -> i32;
        fn GetLastError() -> u32;
    }

    let wide_path: Vec<u16> = OsStr::new(path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let wide_kind: Vec<u16> = kind.encode_utf16().chain(std::iter::once(0)).collect();
    let wide_name: Option<Vec<u16>> = match name {
        ResourceName::Id(_) => None,
        ResourceName::Named(text) => Some(text.encode_utf16().chain(std::iter::once(0)).collect()),
    };
    let name_ptr = match (&wide_name, name) {
        (Some(wide), _) => wide.as_ptr(),
        (None, ResourceName::Id(id)) => id as usize as *const u16,
        (None, ResourceName::Named(_)) => unreachable!(),
    };

    unsafe {
        let handle = BeginUpdateResourceW(wide_path.as_ptr(), 0);
        if handle.is_null() {
            return Err(format!("无法打开文件进行写入（error {}）", GetLastError()));
        }
        let ok = UpdateResourceW(
            handle,
            wide_kind.as_ptr(),
            name_ptr,
            lang,
            data.as_ptr() as *const core::ffi::c_void,
            data.len() as u32,
        );
        if ok == 0 {
            let code = GetLastError();
            EndUpdateResourceW(handle, 1);
            return Err(format!("UpdateResource 失败（error {code}）"));
        }
        if EndUpdateResourceW(handle, 0) == 0 {
            return Err(format!("写入文件失败（error {}）", GetLastError()));
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn write(
    _path: &Path,
    _kind: &str,
    _name: ResourceName<'_>,
    _lang: u16,
    _data: &[u8],
) -> Result<(), String> {
    Err("写回主题目前只支持 Windows".to_string())
}

//! Windows theme package builder (`.theme` + `.msstyles` + wallpapers + icons + OpenGlass `.reg` + installer).
//!
//! Produces a standard uncompressed (Stored) ZIP archive with UTF-8 filename
//! flags so Windows Explorer, 7-Zip, and Linux `unzip` all extract it cleanly
//! without extra crate dependencies.

/// A single file entry to store inside the ZIP archive.
#[derive(Clone, Debug)]
pub struct PackageEntry {
    pub path: String,
    pub data: Vec<u8>,
}

/// Pure-Rust ZIP writer (method 0 / Stored, UTF-8 names).
pub struct ZipBuilder {
    entries: Vec<PackageEntry>,
}

impl ZipBuilder {
    pub fn new() -> Self {
        Self { entries: Vec::new() }
    }

    pub fn add_file(&mut self, path: impl Into<String>, mut data: Vec<u8>) {
        let clean = path.into().replace('\\', "/").trim_start_matches('/').to_string();
        if clean.is_empty() {
            return;
        }
        // Windows Settings (GetPrivateProfileStringW) requires UTF-16LE with BOM for
        // non-ASCII / Chinese DisplayName in .theme INI files; UTF-8 causes mojibake.
        if clean.to_ascii_lowercase().ends_with(".theme")
            && !data.starts_with(&[0xFF, 0xFE])
            && !data.starts_with(&[0xFE, 0xFF])
        {
            if let Ok(text) = std::str::from_utf8(&data) {
                data = encode_utf16le_bom_crlf(text);
            }
        }
        self.entries.push(PackageEntry { path: clean, data });
    }

    pub fn finish(self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        let count = self.entries.len() as u16;

        for entry in &self.entries {
            let name_bytes = entry.path.as_bytes();
            let crc = crc32(&entry.data);
            let size = entry.data.len() as u32;
            let local_offset = out.len() as u32;

            // Local file header (30 bytes + name)
            out.extend_from_slice(&0x0403_4b50u32.to_le_bytes()); // signature
            out.extend_from_slice(&20u16.to_le_bytes()); // version needed (2.0)
            out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 flag
            out.extend_from_slice(&0u16.to_le_bytes()); // method: Stored
            out.extend_from_slice(&0u16.to_le_bytes()); // mod time
            out.extend_from_slice(&0x5921u16.to_le_bytes()); // mod date (2024-09-01)
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&size.to_le_bytes()); // compressed size
            out.extend_from_slice(&size.to_le_bytes()); // uncompressed size
            out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // extra len
            out.extend_from_slice(name_bytes);
            out.extend_from_slice(&entry.data);

            // Central directory header (46 bytes + name)
            central.extend_from_slice(&0x0201_4b50u32.to_le_bytes()); // signature
            central.extend_from_slice(&20u16.to_le_bytes()); // version made by
            central.extend_from_slice(&20u16.to_le_bytes()); // version needed
            central.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 flag
            central.extend_from_slice(&0u16.to_le_bytes()); // method: Stored
            central.extend_from_slice(&0u16.to_le_bytes()); // mod time
            central.extend_from_slice(&0x5921u16.to_le_bytes()); // mod date
            central.extend_from_slice(&crc.to_le_bytes());
            central.extend_from_slice(&size.to_le_bytes());
            central.extend_from_slice(&size.to_le_bytes());
            central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes()); // extra len
            central.extend_from_slice(&0u16.to_le_bytes()); // comment len
            central.extend_from_slice(&0u16.to_le_bytes()); // disk start
            central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
            central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
            central.extend_from_slice(&local_offset.to_le_bytes());
            central.extend_from_slice(name_bytes);
        }

        let cd_offset = out.len() as u32;
        let cd_size = central.len() as u32;
        out.extend_from_slice(&central);

        // End of central directory record (22 bytes)
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // disk number
        out.extend_from_slice(&0u16.to_le_bytes()); // cd start disk
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // comment len
        out
    }
}

impl Default for ZipBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Standard IEEE 802.3 CRC-32.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Encodes UTF-8 text into Windows CRLF UTF-16LE with BOM (standard for `.reg` files).
pub fn encode_utf16le_bom_crlf(text: &str) -> Vec<u8> {
    let normalized = text.replace("\r\n", "\n").replace('\n', "\r\n");
    let mut out = Vec::with_capacity(2 + normalized.len() * 2);
    out.push(0xFF);
    out.push(0xFE);
    for unit in normalized.encode_utf16() {
        out.extend_from_slice(&unit.to_le_bytes());
    }
    out
}

/// Generates a Windows batch installer script for a packaged theme.
pub fn generate_install_bat(folder_name: &str, theme_file_name: &str, has_openglass_reg: bool) -> String {
    let mut bat = String::new();
    bat.push_str("@echo off\r\n");
    bat.push_str("chcp 65001 >nul\r\n");
    bat.push_str("title Windows Theme Package Installer - msstyles Studio\r\n");
    bat.push_str("\r\n");
    bat.push_str(":: Request administrator privileges\r\n");
    bat.push_str("net session >nul 2>&1\r\n");
    bat.push_str("if %errorlevel% neq 0 (\r\n");
    bat.push_str("    echo Requesting Administrator privileges...\r\n");
    bat.push_str("    powershell -Command \"Start-Process -FilePath '%~f0' -Verb RunAs\"\r\n");
    bat.push_str("    exit /b\r\n");
    bat.push_str(")\r\n");
    bat.push_str("\r\n");
    bat.push_str("set \"SRC=%~dp0\"\r\n");
    bat.push_str("set \"DST=%SystemRoot%\\Resources\\Themes\"\r\n");
    bat.push_str("echo.\r\n");
    bat.push_str(&format!("echo Installing theme: {folder_name}\r\n"));
    bat.push_str(&format!("copy /Y \"%SRC%{theme_file_name}\" \"%DST%\\{theme_file_name}\" >nul\r\n"));
    bat.push_str(&format!("xcopy /E /I /Y \"%SRC%{folder_name}\" \"%DST%\\{folder_name}\" >nul\r\n"));
    bat.push_str("echo Theme files copied to %DST%\r\n");
    if has_openglass_reg {
        bat.push_str("\r\n");
        bat.push_str("if exist \"%SRC%OpenGlass.reg\" (\r\n");
        bat.push_str("    set /p APPLY_OG=Import OpenGlass.reg glass settings now? [Y/N]: \r\n");
        bat.push_str("    if /I \"%APPLY_OG%\"==\"Y\" (\r\n");
        bat.push_str("        reg import \"%SRC%OpenGlass.reg\"\r\n");
        bat.push_str("        echo OpenGlass registry settings imported.\r\n");
        bat.push_str("    )\r\n");
        bat.push_str(")\r\n");
    }
    bat.push_str("\r\n");
    bat.push_str("echo.\r\n");
    bat.push_str("echo Done! Note: Third-party Windows themes require SecureUxTheme or UltraUXThemePatcher.\r\n");
    bat.push_str(&format!("start \"\" \"%DST%\\{theme_file_name}\"\r\n"));
    bat.push_str("pause\r\n");
    bat
}

/// Sanitizes a theme/folder name for safe ZIP & Windows paths.
pub fn sanitize_name(name: &str, fallback: &str) -> String {
    let cleaned: String = name
        .trim()
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_standard_vector() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn zip_builder_emits_valid_headers() {
        let mut zb = ZipBuilder::new();
        zb.add_file("Demo.theme", b"[Theme]\r\nDisplayName=Demo\r\n".to_vec());
        zb.add_file("Demo/Demo.msstyles", vec![0x4d, 0x5a, 0x90, 0x00]);
        let zip = zb.finish();
        assert_eq!(&zip[0..4], b"PK\x03\x04");
        assert!(zip.windows(4).any(|w| w == b"PK\x01\x02"));
        assert_eq!(&zip[zip.len() - 22..zip.len() - 18], b"PK\x05\x06");
    }

    #[test]
    fn utf16le_bom_and_crlf() {
        let bytes = encode_utf16le_bom_crlf("A\nB");
        assert_eq!(&bytes[0..2], &[0xFF, 0xFE]);
        // A, \r, \n, B -> 4 UTF-16LE code units = 8 bytes + 2 BOM = 10 bytes
        assert_eq!(bytes.len(), 10);

        // Verify Chinese DisplayName in .theme encodes cleanly to UTF-16LE BOM
        let zh = encode_utf16le_bom_crlf("[Theme]\nDisplayName=猫羽雫 (Win10)\n");
        assert_eq!(&zh[0..2], &[0xFF, 0xFE]);
        let u16s: Vec<u16> = zh[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(
            String::from_utf16(&u16s).unwrap(),
            "[Theme]\r\nDisplayName=猫羽雫 (Win10)\r\n"
        );
    }
}

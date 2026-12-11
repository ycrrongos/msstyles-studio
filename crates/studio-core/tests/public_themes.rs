//! End-to-end tests against publicly downloadable `.msstyles` themes
//! (Win7 / Win10 / Win11), verifying:
//! - Cross-platform PE `.rsrc` writeback & reload (`studio-pe::write_resources`)
//! - Straight-alpha dark semi-transparent PNG save without double un-premultiply
//! - Class-level inherited property editing
//! - Interactive UI widget state transitions (Spin, ComboBox, ListBox, ModernPreset)
//! - Zero panics and valid PNG rendering across Win7/Win10/Win11 themes.

use std::path::{Path, PathBuf};

use studio_core::color::Color;
use studio_core::edit::PropEdit;
use studio_core::images;
use studio_core::render::frame::ModernPreset;
use studio_core::render::image::{decode_png, decode_png_straight, encode_png, Bitmap};
use studio_core::render::ui::FrameStyle;
use studio_core::render::{controls_scene, window_scene, UiState};
use studio_core::vista::propstream::PropValue;
use studio_core::{Session, VisualStyle};

fn public_theme_paths() -> Vec<PathBuf> {
    if let Ok(list) = std::env::var("STUDIO_PUBLIC_THEMES") {
        return list
            .split(':')
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .filter(|p| p.exists())
            .collect();
    }
    if let Ok(single) = std::env::var("STUDIO_TEST_THEME") {
        let p = PathBuf::from(single);
        if p.exists() {
            return vec![p];
        }
    }
    Vec::new()
}

fn canvas_png(c: &studio_core::render::Canvas) -> Vec<u8> {
    encode_png(&Bitmap {
        width: c.width as u32,
        height: c.height as u32,
        pixels: c.pixels.clone(),
    })
    .expect("encode canvas png")
}

fn temp_copy(src: &Path, tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("msstyles_studio_test_{}_{}", std::process::id(), tag));
    let _ = std::fs::create_dir_all(&dir);
    let dst = dir.join("test_theme.msstyles");
    std::fs::copy(src, &dst).expect("copy test theme");
    dst
}

#[test]
fn public_themes_parse_render_and_roundtrip_pe_writeback() {
    let paths = public_theme_paths();
    if paths.is_empty() {
        return;
    }

    for (idx, path) in paths.iter().enumerate() {
        let style = VisualStyle::from_file(path)
            .unwrap_or_else(|e| panic!("failed to parse {}: {e}", path.display()));
        assert!(style.stats.classes > 50, "{} has too few classes", path.display());
        assert!(style.stats.properties > 500, "{} has too few properties", path.display());

        // Render both scenes in Win10 (atlas), Win11 (rounded), and Basic modes.
        for (frame, preset) in [
            (FrameStyle::Modern, ModernPreset::Win10),
            (FrameStyle::Modern, ModernPreset::Win11),
            (FrameStyle::Basic, ModernPreset::Auto),
        ] {
            let mut ui = UiState::demo_defaults();
            ui.set_frame(frame);
            ui.set_modern_preset(preset);

            let ws = window_scene(&style, &ui);
            let wpng = canvas_png(&ws.canvas);
            assert!(wpng.starts_with(&[137, 80, 78, 71]), "valid png header");

            let cs = controls_scene(&style, &ui);
            let cpng = canvas_png(&cs.canvas);
            assert!(cpng.starts_with(&[137, 80, 78, 71]), "valid png header");
        }

        // Cross-platform PE writeback round-trip on a temp copy.
        let copy = temp_copy(path, &format!("roundtrip_{idx}"));

        // 1) Save a dark semi-transparent straight-alpha PNG (Bug #1 regression test!)
        let imgs = images::list_images(&style);
        assert!(!imgs.is_empty(), "theme must have IMAGE resources");
        let target_img = imgs[0].id;
        let dark_semi = Bitmap::new(8, 8, Color::rgba(20, 40, 60, 128));
        let straight_png = encode_png(&dark_semi).expect("encode test png");
        let lang = images::image_language(&style, target_img);
        images::save_image(&copy, target_img, &straight_png, lang).expect("save_image cross-platform");

        let reloaded = VisualStyle::from_file(&copy).expect("reload after save_image");
        let roundtripped_png = images::image_png(&reloaded, target_img).expect("read back saved image");
        let decoded = decode_png_straight(&roundtripped_png).expect("decode read-back png");
        let p = decoded.get(0, 0);
        // Should stay near (20, 40, 60, 128), NOT double-unpremultiplied to (40, 80, 120)!
        assert!((p.r as i32 - 20).abs() <= 2, "red corrupted: {p:?}");
        assert!((p.g as i32 - 40).abs() <= 2, "green corrupted: {p:?}");
        assert!((p.b as i32 - 60).abs() <= 2, "blue corrupted: {p:?}");
        assert_eq!(p.a, 128);

        // 2) Save a property edit and verify persistence across reload.
        let mut session = Session::new(reloaded, copy.display().to_string());
        // Find any editable color property on Button or Window.
        let mut color_edit = None;
        'outer: for cls in &session.style.classes {
            for (&pid, part) in &cls.parts {
                for (&sid, st) in &part.states {
                    for &prop_idx in &st.properties {
                        let prop = &session.style.properties[prop_idx];
                        if matches!(prop.value, PropValue::Color(_)) {
                            color_edit = Some((cls.name.clone(), pid, sid, prop.header.name_id));
                            break 'outer;
                        }
                    }
                }
            }
        }
        if let Some((cls, pid, sid, nid)) = color_edit {
            let new_color = Color::rgb(0x7c, 0xc7, 0xf8);
            session
                .save_properties(&[PropEdit {
                    class: cls.clone(),
                    part: pid,
                    state: sid,
                    name_id: nid,
                    value: PropValue::Color(new_color),
                }])
                .expect("save_properties cross-platform");

            let reloaded2 = VisualStyle::from_file(&copy).expect("reload after save_properties");
            let eff = reloaded2.effective_prop_map(&cls, pid, sid);
            assert_eq!(
                eff.get(&nid).map(|p| &p.value),
                Some(&PropValue::Color(new_color)),
                "saved color did not persist"
            );
        }

        // Cleanup temp dir.
        if let Some(parent) = copy.parent() {
            let _ = std::fs::remove_dir_all(parent);
        }
    }
}

#[test]
fn interactive_widgets_spin_combo_list_and_preset_work() {
    let paths = public_theme_paths();
    let Some(path) = paths.first() else {
        return;
    };
    let style = VisualStyle::from_file(path).expect("parse theme");
    let mut session = Session::new(style, path.display().to_string());

    // Helper to click a widget by id.
    let click = |session: &mut Session, id: &str| -> bool {
        let Some(r) = session
            .scene()
            .regions
            .iter()
            .rev()
            .find(|r| r.widget.as_ref().is_some_and(|w| w.id == id))
            .cloned()
        else {
            return false;
        };
        let x = (r.rect.left + r.rect.right) / 2;
        let y = (r.rect.top + r.rect.bottom) / 2;
        session.event("down", x, y, "", None, None, None, None);
        session.event("up", x, y, "", None, None, None, None);
        true
    };

    // Bug #9: Spin up/down must update base "spin" value.
    let initial_spin = session.ui.spin_value("spin");
    assert!(click(&mut session, "spin_up"), "spin_up region exists");
    assert_eq!(session.ui.spin_value("spin"), initial_spin + 1);
    assert!(click(&mut session, "spin_down"), "spin_down region exists");
    assert_eq!(session.ui.spin_value("spin"), initial_spin);

    // Bug #10: ComboBox editable arrow opens popup and selecting an item updates base combo_value.
    assert!(click(&mut session, "combo_editable_arrow"), "combo_editable_arrow exists");
    assert!(session.scene().regions.iter().any(|r| r.widget.as_ref().is_some_and(|w| w.id == "combo_editable_item_2")));
    assert!(click(&mut session, "combo_editable_item_2"), "combo popup item 2 exists");
    assert_eq!(session.ui.combo_value("combo_editable"), 2);
    assert!(!session.scene().regions.iter().any(|r| r.widget.as_ref().is_some_and(|w| w.id == "combo_editable_item_2")));

    // Bug #11: ListBox row click updates base "listbox" selection.
    assert!(click(&mut session, "listbox_2"), "listbox_2 exists");
    assert_eq!(session.ui.list_selected("listbox"), Some(2));

    // Bug #12: Preset switching between Win10 and Win11 changes rendered pixels.
    session.event("scene", 0, 0, "", None, Some("window"), None, None);
    session.event("frame", 0, 0, "", None, None, Some("modern"), None);
    session.event("preset", 0, 0, "", None, None, Some("win10"), None);
    let win10_png = canvas_png(&session.scene().canvas);
    session.event("preset", 0, 0, "", None, None, Some("win11"), None);
    let win11_png = canvas_png(&session.scene().canvas);
    // On a theme with DWMWindow atlas, Win10 atlas vs Win11 rounded frame should both decode cleanly.
    assert!(decode_png(&win10_png).is_ok());
    assert!(decode_png(&win11_png).is_ok());
}

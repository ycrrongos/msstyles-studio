//! 真实主题回归测试。
//!
//! 样本不随仓库分发（体积 + 版权），需要 `fixtures/` 目录里存在：
//!   aero-26100.msstyles   当前系统 aero（Win11 26100）
//!   MaoyuNing.msstyles    374 类 / 11576 属性的 standalone 主题
//!   w7_aero.msstyles      msstyleEditor 测试夹具（MIT 仓库）
//!
//! 缺样本时测试**失败**并打印获取方法，不静默跳过——否则计数回归会假通过。
//! 计数基准来自 `tools/ref-dump`（libmsstyle 参考实现），见 `compare.ps1`。

use std::path::{Path, PathBuf};

use studio_core::render::UiState;
use studio_core::VisualStyle;

fn fixture(name: &str) -> PathBuf {
    if let Ok(dir) = std::env::var("STUDIO_FIXTURES") {
        return Path::new(&dir).join(name);
    }
    // Tests run with the package root as cwd; fixtures live at the repo root.
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures")
        .join(name);
    assert!(
        path.exists(),
        "缺少样本 {}（放到 fixtures/ 或设置 STUDIO_FIXTURES）。\n\
         aero-26100.msstyles 取 C:\\Windows\\Resources\\Themes\\aero\\aero.msstyles；\n\
         MaoyuNing.msstyles 取 sg11\\MaoyuNing\\Themes\\MaoyuNing\\MaoyuNing.msstyles；\n\
         w7_aero.msstyles 取 refs\\msstyleEditor\\libmsstyleTests\\styles\\w7_aero.msstyles。",
        path.display()
    );
    path
}

#[test]
fn aero_26100_counts_match_libmsstyle() {
    let style = VisualStyle::from_file(fixture("aero-26100.msstyles")).expect("parse aero");
    assert_eq!(style.platform.to_string(), "Win11");
    assert_eq!(style.stats.classes, 344);
    assert_eq!(style.stats.classes_with_properties, 338);
    assert_eq!(style.stats.parts, 3364);
    assert_eq!(style.stats.states, 12292);
    assert_eq!(style.stats.properties, 9071);
    assert_eq!(style.stats.colors, 1208);
    assert_eq!(style.stats.unique_images, 1241);
    assert!(style.stats.parse_errors.is_empty(), "{:?}", style.stats.parse_errors);
    assert_eq!(style.stats.skipped_bytes, 0);
}

#[test]
fn maoyuning_counts_match_release_notes() {
    // 与 `主题验收-最终.md` 的 r10 口径一致：374 类 / 11576 属性 / 1511 颜色 / 1294 去重图片。
    let style = VisualStyle::from_file(fixture("MaoyuNing.msstyles")).expect("parse MaoyuNing");
    assert_eq!(style.platform.to_string(), "Win11");
    assert_eq!(style.stats.classes, 374);
    assert_eq!(style.stats.classes_with_properties, 368);
    assert_eq!(style.stats.parts, 3707);
    assert_eq!(style.stats.states, 13321);
    assert_eq!(style.stats.properties, 11576);
    assert_eq!(style.stats.colors, 1511);
    assert_eq!(style.stats.unique_images, 1294);
    assert!(style.stats.parse_errors.is_empty(), "{:?}", style.stats.parse_errors);
}

#[test]
fn win7_aero_counts_match_libmsstyle() {
    let style = VisualStyle::from_file(fixture("w7_aero.msstyles")).expect("parse w7 aero");
    assert_eq!(style.platform.to_string(), "Win7");
    assert_eq!(style.stats.classes, 257);
    assert_eq!(style.stats.properties, 5316);
    assert_eq!(style.stats.colors, 700);
}

#[test]
fn known_parts_get_names_from_tables() {
    let style = VisualStyle::from_file(fixture("aero-26100.msstyles")).expect("parse aero");
    let window = style.class_by_name("Window").expect("Window class");
    assert!(window.known);
    assert!(window.parts.values().any(|p| p.name == "CAPTION"));
    let button = style.class_by_name("Button").expect("Button class");
    let push = button.parts.values().find(|p| p.name == "PUSHBUTTON").expect("push button part");
    assert!(push.states.values().any(|s| s.name == "PRESSED"));
}

#[test]
fn property_lookup_finds_bgtype() {
    let style = VisualStyle::from_file(fixture("aero-26100.msstyles")).expect("parse aero");
    // BGTYPE = 4001; every visible part should carry one.
    let mut found = 0;
    for class in &style.classes {
        for part in class.parts.values() {
            for state in part.states.values() {
                for index in &state.properties {
                    if style.properties[*index].header.name_id == 4001 {
                        found += 1;
                    }
                }
            }
        }
    }
    assert!(found > 800, "found {found} BGTYPE properties");
}

#[test]
fn window_scene_has_hit_regions() {
    let style = VisualStyle::from_file(fixture("aero-26100.msstyles")).expect("parse aero");
    let scene = studio_core::render::window_scene(&style, &UiState::demo_defaults());
    assert!(scene.regions.len() > 20, "{} regions", scene.regions.len());

    let button = scene
        .regions
        .iter()
        .find(|r| r.class == "Button" && r.part_name == "PUSHBUTTON")
        .expect("push button region");
    assert!(scene.region_at(button.rect.left + 3, button.rect.top + 3).is_some());

    // The canvas must contain pixels other than the desktop gradient.
    let distinct = scene
        .canvas
        .pixels
        .iter()
        .filter(|p| p.r > 200 && p.g > 200 && p.b > 200)
        .count();
    assert!(distinct > 1000, "only {distinct} light pixels — images probably did not draw");
}

#[test]
fn controls_scene_covers_the_reference_demo_controls() {
    let style = VisualStyle::from_file(fixture("aero-26100.msstyles")).expect("parse aero");
    let scene = studio_core::render::controls_scene(&style, &UiState::demo_defaults());
    // The reference Control Demo (msstyleEditor) has push/radio/check/edit/combo,
    // group box + spinner, progress bars, listbox, listview, treeview,
    // trackbar, scrollbars, tabs, menu and status bar.
    for id in [
        "btn_standard", "btn_disabled", "radio_unset", "chk_tristate", "edit_normal",
        "combo_editable", "spin_up", "prog_error", "listbox_0", "listview_0",
        "treeview_glyph_0", "trackbar", "scrollbar_v_thumb", "tabs_1", "menu_0",
    ] {
        assert!(
            scene.regions.iter().any(|r| r.widget.as_ref().map(|w| w.id == id).unwrap_or(false)),
            "missing widget {id}"
        );
    }
    assert!(scene.texts.len() > 20, "{} texts", scene.texts.len());
}

#[test]
fn all_fixtures_render_both_scenes() {
    for name in ["aero-26100.msstyles", "MaoyuNing.msstyles", "w7_aero.msstyles"] {
        let style = VisualStyle::from_file(fixture(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        let ui = UiState::demo_defaults();
        let window = studio_core::render::window_scene(&style, &ui);
        let controls = studio_core::render::controls_scene(&style, &ui);
        assert!(window.regions.len() > 20, "{name}: window regions");
        assert!(controls.regions.len() > 15, "{name}: controls regions");
        // Encoding must round-trip (the UI receives PNG data).
        let png = studio_core::render::encode_png(&window.canvas.to_bitmap()).expect("encode preview");
        assert!(png.len() > 1000);
    }
}

#[test]
fn both_window_frames_render() {
    let style = VisualStyle::from_file(fixture("aero-26100.msstyles")).expect("parse aero");
    let mut ui = UiState::demo_defaults();

    ui.set_frame(studio_core::render::ui::FrameStyle::Basic);
    let basic = studio_core::render::window_scene(&style, &ui);
    assert!(basic.regions.iter().any(|r| r.class == "Window"));
    assert!(!basic.regions.iter().any(|r| r.class == "DWMWindow"));

    ui.set_frame(studio_core::render::ui::FrameStyle::Modern);
    let modern = studio_core::render::window_scene(&style, &ui);
    assert!(modern.regions.iter().any(|r| r.class == "DWMWindow"));
    assert!(modern
        .regions
        .iter()
        .any(|r| r.widget.as_ref().map(|w| w.id.as_str()) == Some("cap_close")));
}

#[test]
fn image_resources_list_and_decode() {
    let style = VisualStyle::from_file(fixture("aero-26100.msstyles")).expect("parse aero");
    let images = studio_core::images::list_images(&style);
    assert!(images.len() > 1000, "images={}", images.len());
    let png = studio_core::images::image_png(&style, 526).expect("image 526");
    let bitmap = studio_core::render::decode_png(&png).expect("decode exported png");
    assert_eq!((bitmap.width, bitmap.height), (13, 66));
}

#[test]
fn frame_presets_and_auto_metrics() {
    use studio_core::render::{frame_metrics, ModernPreset};
    let style = VisualStyle::from_file(fixture("aero-26100.msstyles")).expect("parse aero");

    let auto = frame_metrics(&style, ModernPreset::Auto);
    assert!(auto.caption_height >= 30, "caption={}", auto.caption_height);
    assert!(auto.button_w >= 40 && auto.button_h >= 20, "button={}x{}", auto.button_w, auto.button_h);
    assert_eq!(auto.radius, 8, "Win11 themes auto-detect rounded corners");

    let win8 = frame_metrics(&style, ModernPreset::Win8);
    assert_eq!(win8.radius, 0);
    let win10 = frame_metrics(&style, ModernPreset::Win10);
    assert_eq!(win10.radius, 0);
    let win11 = frame_metrics(&style, ModernPreset::Win11);
    assert_eq!(win11.radius, 8);
    assert!(win11.caption_height > win8.caption_height);
}

#[test]
fn filesystem_listing_uses_plain_absolute_paths() {
    let (resolved, entries) = studio_core::fs::list(".").expect("list current dir");
    assert!(!resolved.starts_with(r"\\?\"), "verbatim prefix leaked: {resolved}");
    assert!(entries.iter().any(|e| e.is_dir), "expected at least one directory");
    assert!(entries.iter().all(|e| !e.path.starts_with(r"\\?\")), "child path has verbatim prefix");
}

#[test]
fn property_edit_patches_variant_stream_in_place() {
    use studio_core::edit::{apply, PropEdit};
    use studio_core::vista::propstream::{records, PropValue};

    let style = VisualStyle::from_file(fixture("aero-26100.msstyles")).expect("parse aero");
    let edits = vec![PropEdit {
        class: "Button".to_string(),
        part: 1,
        state: 1,
        name_id: 3803, // TEXTCOLOR
        value: PropValue::Color(studio_core::color::Color::rgb(255, 0, 0)),
    }];
    let applied = apply(&style, &edits).expect("apply edit");
    let original_len = style
        .resources
        .resources
        .iter()
        .find(|r| {
            r.kind == studio_pe::ResId::name("VARIANT") && r.name == studio_pe::ResId::name("NORMAL")
        })
        .expect("variant")
        .data
        .len();
    assert_eq!(applied.data.len(), original_len, "in-place patch must not resize the stream");

    let class_id = style.class_by_name("Button").expect("Button class").id as i32;
    let records = records(&applied.data);
    let record = records
        .iter()
        .find(|r| r.header.part_id == 1 && r.header.name_id == 3803 && r.header.class_id == class_id)
        .expect("patched record");
    let payload = &applied.data[record.payload_at..record.payload_at + 4];
    assert_eq!(payload, [255u8, 0, 0, 0], "COLORREF is 0x00BBGGRR");
}

#[test]
fn property_edit_json_roundtrips() {
    use studio_core::edit::edits_from_json;
    let text = r##"{"edits":[
        {"class":"Button","part":1,"state":1,"nameId":3803,"type":"color","value":"#ff0000"},
        {"class":"Button","part":1,"state":0,"nameId":3601,"type":"margins","value":[8,6,8,6]}
    ]}"##;
    let edits = edits_from_json(text).expect("parse edits");
    assert_eq!(edits.len(), 2);
    assert_eq!(edits[0].name_id, 3803);
    assert_eq!(edits[1].name_id, 3601);
}

#[test]
fn scrollbar_and_trackbar_interactions() {
    use studio_core::render::{controls_scene, Scene, UiState};

    fn region(scene: &Scene, id: &str) -> studio_core::render::Region {
        scene
            .regions
            .iter()
            .rev()
            .find(|r| r.widget.as_ref().map(|w| w.id.as_str()) == Some(id))
            .unwrap_or_else(|| panic!("missing region {id}"))
            .clone()
    }
    fn center(region: &studio_core::render::Region) -> (i32, i32) {
        (
            region.rect.left + region.rect.width() / 2,
            region.rect.top + region.rect.height() / 2,
        )
    }

    let style = VisualStyle::from_file(fixture("aero-26100.msstyles")).expect("parse aero");
    let mut ui = UiState::demo_defaults();

    // Arrow button scrolls by one line.
    let scene = controls_scene(&style, &ui);
    let before = ui.scroll_value("scrollbar_v");
    let line = region(&scene, "scrollbar_v_line_down");
    let (x, y) = center(&line);
    assert!(ui.on_down(Some(&line), x, y));
    assert!(ui.on_up(Some(&line), x, y));
    assert!(ui.scroll_value("scrollbar_v") > before, "arrow click did not scroll");

    // Track page button scrolls by a page.
    let scene = controls_scene(&style, &ui);
    let before = ui.scroll_value("scrollbar_v");
    let page = region(&scene, "scrollbar_v_page_down");
    let (x, y) = center(&page);
    ui.on_down(Some(&page), x, y);
    ui.on_up(Some(&page), x, y);
    assert!(ui.scroll_value("scrollbar_v") > before, "page click did not scroll");

    // Dragging the thumb follows the pointer over the real travel distance.
    let scene = controls_scene(&style, &ui);
    let thumb = region(&scene, "scrollbar_v_thumb");
    let (x, y) = (thumb.rect.left + 5, thumb.rect.top + 5);
    let start = ui.scroll_value("scrollbar_v");
    ui.on_down(Some(&thumb), x, y);
    ui.on_move(Some(&thumb), x, y + 40);
    assert!(
        ui.scroll_value("scrollbar_v") > start,
        "thumb drag did not move the scrollbar"
    );
    ui.on_move(Some(&thumb), x, 10_000);
    assert!((ui.scroll_value("scrollbar_v") - 1.0).abs() < 1e-6);
    ui.on_up(Some(&thumb), x, 10_000);

    // Trackbar: clicking jumps and dragging maps 1 px to 1 px of travel.
    let scene = controls_scene(&style, &ui);
    let track = region(&scene, "trackbar");
    let (x, y) = (track.rect.left + 5, track.rect.top + 5);
    ui.on_down(Some(&track), x, y);
    let after_down = ui.track_value("trackbar");
    ui.on_move(Some(&track), x + 30, y);
    let after_drag = ui.track_value("trackbar");
    assert!(
        (after_drag - after_down - 30.0 / 154.0).abs() < 0.02,
        "trackbar drag {after_down} -> {after_drag} does not follow the track"
    );
}

#[test]
fn scrollbar_wheel_repeat_and_menu_checks() {
    use studio_core::render::{controls_scene, Scene, UiState};

    fn region(scene: &Scene, id: &str) -> studio_core::render::Region {
        scene
            .regions
            .iter()
            .rev()
            .find(|r| r.widget.as_ref().map(|w| w.id.as_str()) == Some(id))
            .unwrap_or_else(|| panic!("missing region {id}"))
            .clone()
    }
    fn click(ui: &mut UiState, region: &studio_core::render::Region) {
        let x = region.rect.left + region.rect.width() / 2;
        let y = region.rect.top + region.rect.height() / 2;
        ui.on_down(Some(region), x, y);
        ui.on_up(Some(region), x, y);
    }

    let style = VisualStyle::from_file(fixture("aero-26100.msstyles")).expect("parse aero");
    let mut ui = UiState::demo_defaults();

    // Wheel over the scrollbar: one notch scrolls three lines.
    let scene = controls_scene(&style, &ui);
    let thumb = region(&scene, "scrollbar_v_thumb");
    let before = ui.scroll_value("scrollbar_v");
    assert!(ui.on_wheel(Some(&thumb), -1));
    assert!(ui.scroll_value("scrollbar_v") < before);
    assert!(ui.on_wheel(Some(&thumb), 1));

    // Holding an arrow repeats the line step until release.
    let scene = controls_scene(&style, &ui);
    let line = region(&scene, "scrollbar_v_line_down");
    let (x, y) = (line.rect.left + 4, line.rect.top + 4);
    ui.on_down(Some(&line), x, y);
    let before = ui.scroll_value("scrollbar_v");
    assert!(ui.repeat());
    assert!(ui.repeat());
    assert!(ui.scroll_value("scrollbar_v") >= before + 0.079);
    ui.on_up(Some(&line), x, y);
    assert!(!ui.repeat(), "repeat must stop after release");

    // 查看 menu: clicking a checkable item toggles it and closes the popup.
    let scene = controls_scene(&style, &ui);
    click(&mut ui, &region(&scene, "menu_2"));
    assert_eq!(ui.menu_open(), Some(2));
    assert!(ui.menu_checked(2, 0));
    let scene = controls_scene(&style, &ui);
    click(&mut ui, &region(&scene, "menu_2_0"));
    assert_eq!(ui.menu_open(), None);
    assert!(!ui.menu_checked(2, 0));
    // Re-open: the popup paints POPUPCHECK for the still-checked 状态栏 item.
    let scene = controls_scene(&style, &ui);
    click(&mut ui, &region(&scene, "menu_2"));
    let scene = controls_scene(&style, &ui);
    assert!(ui.menu_checked(2, 1));
    assert!(
        scene.regions.iter().any(|r| r.part == 11),
        "POPUPCHECK should be drawn for the checked item"
    );
}

#[test]
fn windows_theme_test_samples_render_scrollbars_and_menu() {
    use studio_core::render::{controls_scene, Scene, UiState};

    fn click(ui: &mut UiState, region: &studio_core::render::Region) {
        let x = region.rect.left + region.rect.width() / 2;
        let y = region.rect.top + region.rect.height() / 2;
        ui.on_down(Some(region), x, y);
        ui.on_up(Some(region), x, y);
    }
    fn region(scene: &Scene, id: &str) -> studio_core::render::Region {
        scene
            .regions
            .iter()
            .rev()
            .find(|r| r.widget.as_ref().map(|w| w.id.as_str()) == Some(id))
            .unwrap_or_else(|| panic!("missing region {id}"))
            .clone()
    }

    // Optional user-supplied samples: skip silently when the folder is absent.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../WindowsTheme-test");
    let themes = [
        "10f11/win11/win11.msstyles",
        "Chi/Chi Win 20H2 by andrea_37/Chi Win 20H2 by andrea_37.msstyles",
        "Porcelain/Porcelain/Porcelain V2.msstyles",
    ];
    let mut seen = 0;
    for relative in themes {
        let path = root.join(relative);
        if !path.exists() {
            continue;
        }
        seen += 1;
        let style = VisualStyle::from_file(&path).expect("parse WindowsTheme-test style");
        let mut ui = UiState::demo_defaults();
        let scene = controls_scene(&style, &ui);
        assert!(region(&scene, "scrollbar_v_thumb").rect.height() > 0);
        assert!(region(&scene, "scrollbar_h_thumb").rect.width() > 0);

        let menu = region(&scene, "menu_2");
        click(&mut ui, &menu);
        let scene = controls_scene(&style, &ui);
        assert!(
            scene.regions.iter().any(|r| r.part == 11),
            "{relative}: 查看 menu should paint POPUPCHECK"
        );
    }
    if seen == 0 {
        eprintln!("WindowsTheme-test not found; skipped");
    }
}

#[test]
fn tabs_and_arrow_controls_have_clean_hit_regions() {
    use studio_core::render::{controls_scene, UiState};

    let style = VisualStyle::from_file(fixture("aero-26100.msstyles")).expect("parse aero");
    let ui = UiState::demo_defaults();
    let scene = controls_scene(&style, &ui);

    let tabs: Vec<_> = scene.regions.iter().filter(|r| r.class == "Tab").collect();
    assert_eq!(tabs.len(), 4, "one hit region per tab");
    assert!(tabs.iter().all(|r| r.widget.is_some()), "no decorative tab regions");
    for tab in &tabs {
        assert_eq!((tab.rect.width(), tab.rect.height()), (84, 26));
        assert!(tab.widget.as_ref().unwrap().id.starts_with("tabs_"));
    }

    // Combobox dropdown and spinner arrows stay clickable.
    for id in ["combo_editable_arrow", "combo_list_arrow", "spin_up", "spin_down"] {
        assert!(
            scene
                .regions
                .iter()
                .any(|r| r.widget.as_ref().map(|w| w.id.as_str()) == Some(id)),
            "missing {id}"
        );
    }
}

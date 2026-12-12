//! `studio` — command line front end for msstyles-studio.
//!
//! M1 scope: inspect a Vista+ `.msstyles` and print the same class / part /
//! state / property counts the reference implementation (`libmsstyle`) sees.

use std::path::PathBuf;
use std::process::ExitCode;

use studio_core::tables::Tables;
use studio_core::vista::propstream::{PropValue, StyleProperty};
use studio_core::VisualStyle;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("错误：{message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let Some(command) = args.first() else {
        print_usage();
        return Ok(());
    };
    match command.as_str() {
        "inspect" => {
            let mut file: Option<PathBuf> = None;
            let mut json = false;
            let mut class: Option<String> = None;
            let mut show_props = false;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--json" => json = true,
                    "--props" => show_props = true,
                    "--class" => {
                        i += 1;
                        class = Some(args.get(i).ok_or("--class 需要类名")?.clone());
                    }
                    other if other.starts_with("--") => {
                        return Err(format!("未知参数 {other}"));
                    }
                    other => file = Some(PathBuf::from(other)),
                }
                i += 1;
            }
            let file = file.ok_or("inspect 需要一个 .msstyles 路径")?;
            let style = VisualStyle::from_file(&file).map_err(|e| e.to_string())?;
            if json {
                print_json(&style, &file);
            } else {
                print_human(&style, &file, class.as_deref(), show_props);
            }
            Ok(())
        }
        "image" => {
            let mut file: Option<PathBuf> = None;
            let mut id: Option<i32> = None;
            let mut out: Option<PathBuf> = None;
            let mut stream = false;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--stream" => stream = true,
                    "--id" => {
                        i += 1;
                        id = Some(args.get(i).ok_or("--id 需要图片资源号")?.parse().map_err(|_| "--id 必须是数字")?);
                    }
                    "--out" => {
                        i += 1;
                        out = Some(PathBuf::from(args.get(i).ok_or("--out 需要输出路径")?));
                    }
                    other if other.starts_with("--") => return Err(format!("未知参数 {other}")),
                    other => file = Some(PathBuf::from(other)),
                }
                i += 1;
            }
            let file = file.ok_or("image 需要一个 .msstyles 路径")?;
            let id = id.ok_or("image 需要 --id <资源号>")?;
            let out = out.ok_or("image 需要 --out <out.png>")?;
            let style = VisualStyle::from_file(&file).map_err(|e| e.to_string())?;
            let data = if stream {
                style.stream(id).ok_or_else(|| format!("没有 STREAM 资源 #{id}"))?
            } else {
                style.image(id).ok_or_else(|| format!("没有 IMAGE 资源 #{id}"))?
            };
            let bmp = studio_core::render::decode_png(data).map_err(|e| e.to_string())?;
            let png = studio_core::render::encode_png(&bmp).map_err(|e| e.to_string())?;
            std::fs::write(&out, png).map_err(|e| e.to_string())?;
            println!(
                "{} #{id}: {}×{}，已写出 {}（原始 {} B）",
                if stream { "STREAM" } else { "IMAGE" },
                bmp.width,
                bmp.height,
                out.display(),
                data.len()
            );
            Ok(())
        }
        "serve" => {
            let mut port: u16 = 43130;
            let mut file: Option<PathBuf> = None;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--port" => {
                        i += 1;
                        port = args
                            .get(i)
                            .ok_or("--port 需要端口号")?
                            .parse()
                            .map_err(|_| "--port 必须是数字")?;
                    }
                    other if other.starts_with("--") => return Err(format!("未知参数 {other}")),
                    other => file = Some(PathBuf::from(other)),
                }
                i += 1;
            }
            serve(port, file)
        }
        "preview" => {
            let mut file: Option<PathBuf> = None;
            let mut scene_name = "window".to_string();
            let mut out: Option<PathBuf> = None;
            let mut regions: Option<PathBuf> = None;
            let mut frame = "basic".to_string();
            let mut preset = "auto".to_string();
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--scene" => {
                        i += 1;
                        scene_name = args.get(i).ok_or("--scene 需要 window 或 controls")?.clone();
                    }
                    "--frame" => {
                        i += 1;
                        frame = args.get(i).ok_or("--frame 需要 basic 或 modern")?.clone();
                    }
                    "--preset" => {
                        i += 1;
                        preset = args.get(i).ok_or("--preset 需要 auto/win8/win10/win11")?.clone();
                    }
                    "--out" => {
                        i += 1;
                        out = Some(PathBuf::from(args.get(i).ok_or("--out 需要输出路径")?));
                    }
                    "--regions" => {
                        i += 1;
                        regions = Some(PathBuf::from(args.get(i).ok_or("--regions 需要输出路径")?));
                    }
                    other if other.starts_with("--") => return Err(format!("未知参数 {other}")),
                    other => file = Some(PathBuf::from(other)),
                }
                i += 1;
            }
            let file = file.ok_or("preview 需要一个 .msstyles 路径")?;
            let out = out.ok_or("preview 需要 --out <out.png>")?;
            let style = VisualStyle::from_file(&file).map_err(|e| e.to_string())?;
            let ui = studio_core::render::UiState::demo_defaults();
            let mut ui = ui;
            ui.set_frame(studio_core::render::ui::FrameStyle::from_name(&frame));
            ui.set_modern_preset(studio_core::render::ModernPreset::from_name(&preset));
            let scene = match scene_name.as_str() {
                "window" => studio_core::render::window_scene(&style, &ui),
                "controls" => studio_core::render::controls_scene(&style, &ui),
                other => return Err(format!("未知场景 {other}（window / controls）")),
            };
            let png = studio_core::render::encode_png(&scene.canvas.to_bitmap()).map_err(|e| e.to_string())?;
            std::fs::write(&out, png).map_err(|e| e.to_string())?;
            if let Some(path) = regions {
                write_regions_json(&scene, &scene_name, &path)?;
            }
            println!(
                "{}×{}，{} 个命中区域，{} 段文字 → {}",
                scene.canvas.width,
                scene.canvas.height,
                scene.regions.len(),
                scene.texts.len(),
                out.display()
            );
            Ok(())
        }
        "props" => {
            let mut file: Option<PathBuf> = None;
            let mut out: Option<PathBuf> = None;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--tsv" => {
                        i += 1;
                        out = Some(PathBuf::from(args.get(i).ok_or("--tsv 需要输出路径")?));
                    }
                    other if other.starts_with("--") => return Err(format!("未知参数 {other}")),
                    other => file = Some(PathBuf::from(other)),
                }
                i += 1;
            }
            let file = file.ok_or("props 需要一个 .msstyles 路径")?;
            let out = out.ok_or("props 需要 --tsv <out.tsv>")?;
            let style = VisualStyle::from_file(&file).map_err(|e| e.to_string())?;
            write_props_tsv(&style, &out)?;
            Ok(())
        }
        "classes" => {            let file = args.get(1).ok_or("classes 需要一个 .msstyles 路径")?;
            let style = VisualStyle::from_file(file).map_err(|e| e.to_string())?;
            for class in &style.classes {
                let props: usize = class
                    .parts
                    .values()
                    .flat_map(|p| p.states.values())
                    .map(|s| s.properties.len())
                    .sum();
                println!("{:4}  {:<40} parts={:<4} props={}", class.id, class.name, class.parts.len(), props);
            }
            Ok(())
        }
        "-h" | "--help" | "help" => {
            print_usage();
            Ok(())
        }
        other => Err(format!("未知命令 {other}（用 --help 查看用法）")),
    }
}

fn print_usage() {
    println!(
        "studio — msstyles-studio 命令行\n\
         \n\
         用法:\n\
         \x20 studio inspect <file.msstyles> [--json] [--class <类名>] [--props]\n\
         \x20 studio classes <file.msstyles>\n\
         \x20 studio props <file.msstyles> --tsv <out.tsv>   （与参考实现逐行对比用）\n\
         \x20 studio preview <file.msstyles> [--scene window|controls] --out <png> [--regions <json>]\n\
         \x20 studio serve [file.msstyles] [--port 43130]   （本地预览服务，浏览器打开）\n\
         \x20 studio image <file.msstyles> --id <n> --out <png>\n\
         \n\
         --json     输出完整机器可读模型（类/部件/状态/属性）\n\
         --class    只看某个类\n\
         --props    人类可读模式下展开属性"
    );
}

fn print_human(style: &VisualStyle, file: &std::path::Path, class: Option<&str>, show_props: bool) {
    let s = &style.stats;
    let size = std::fs::metadata(file).map(|m| m.len()).unwrap_or(0);
    println!("文件      {} ({} B)", file.display(), size);
    println!("平台      {}  （CMAP 语言 {}）", style.platform, format_languages(&style.cmap_languages));
    println!(
        "类        {}（其中 {} 个有属性，{} 个上游表未覆盖）",
        s.classes,
        s.classes_with_properties,
        style.classes.iter().filter(|c| !c.known).count()
    );
    println!("部件      {}", s.parts);
    println!("状态      {}", s.states);
    println!("属性      {}", s.properties);
    println!(
        "  颜色 {}  图片 {}（去重 {}）  枚举 {}  整数 {}  布尔 {}  字串 {}  字体 {}  边距 {}  矩形 {}  位置 {}  列表 {}  图集 {}  未知 {}",
        s.colors,
        s.images,
        s.unique_images,
        s.enums,
        s.ints,
        s.bools,
        s.strings,
        s.fonts,
        s.margins,
        s.rects,
        s.positions,
        s.lists,
        s.streams,
        s.raw
    );
    if s.properties_dropped_unknown_class > 0 {
        println!("  丢弃（类 id 不在 CMAP） {}", s.properties_dropped_unknown_class);
    }
    println!("跳过      {} 字节 / {} 处", s.skipped_bytes, s.skip_count);
    if !s.parse_errors.is_empty() {
        println!("解析错误：");
        for e in &s.parse_errors {
            println!("  {e}");
        }
    }
    let resources = style.resource_summary();
    let summary: Vec<String> = resources
        .iter()
        .map(|(kind, count)| format!("{kind}×{count}"))
        .collect();
    println!("资源      {}", summary.join("  "));

    if let Some(name) = class {
        match style.class_by_name(name) {
            None => println!("\n没有类 {name}"),
            Some(cls) => {
                println!("\n类 {} (#{})  known={}", cls.name, cls.id, cls.known);
                let tables = Tables::load();
                for part in cls.parts.values() {
                    println!("  部件 {} (#{})", part.name, part.id);
                    for state in part.states.values() {
                        println!(
                            "    状态 {} (#{})  {} 项",
                            state.name,
                            state.id,
                            state.properties.len()
                        );
                        if show_props {
                            for index in &state.properties {
                                let prop = &style.properties[*index];
                                println!("      {}", format_property(prop, tables));
                            }
                        }
                    }
                }
            }
        }
    }
}

fn format_property(prop: &StyleProperty, tables: &Tables) -> String {
    let name = tables
        .property_name(prop.header.name_id)
        .map(str::to_string)
        .unwrap_or_else(|| format!("#{}", prop.header.name_id));
    let value = match &prop.value {
        PropValue::Enum(v) => match tables.enum_list_for(prop.header.name_id) {
            Some(list) => list
                .iter()
                .find(|e| e.value == *v)
                .map(|e| format!("{} ({})", e.name, v))
                .unwrap_or_else(|| format!("未知枚举值 {v}")),
            None => format!("{v}"),
        },
        other => other.display(),
    };
    format!("{name:<28} {:<8} {value}", prop.value.type_name())
}

/// One line per property, in the same format as `tools/ref-dump/Dump.cs`.
/// Sorted so the two implementations can be diffed line by line.
fn write_props_tsv(style: &VisualStyle, path: &std::path::Path) -> Result<(), String> {
    let mut rows = Vec::with_capacity(style.properties.len());
    for class in &style.classes {
        for part in class.parts.values() {
            for state in part.states.values() {
                for index in &state.properties {
                    let prop = &style.properties[*index];
                    rows.push(format!(
                        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                        class.name,
                        part.id,
                        state.id,
                        prop.header.name_id,
                        prop.header.type_id,
                        prop.header.short_flag,
                        prop.header.size_in_bytes,
                        tsv_value(&prop.value)
                    ));
                }
            }
        }
    }
    rows.sort();
    std::fs::write(path, rows.join("\n") + "\n").map_err(|e| e.to_string())
}

fn tsv_value(value: &PropValue) -> String {
    match value {
        PropValue::Enum(v)
        | PropValue::Int(v)
        | PropValue::Image(v)
        | PropValue::FontId(v)
        | PropValue::DiskStream(v) => v.to_string(),
        PropValue::Bool(v) => if *v { "1" } else { "0" }.to_string(),
        PropValue::Color(c) => format!("{},{},{}", c.r, c.g, c.b),
        // The reference prints `Margins.Left, Right, Top, Bottom`; its RECTTYPE
        // stores (left, top, right, bottom) in that same struct, so both types
        // come out as left,right,top,bottom.
        PropValue::Margins(m) => format!("{},{},{},{}", m.left, m.right, m.top, m.bottom),
        PropValue::Rect(r) => format!("{},{},{},{}", r.left, r.right, r.top, r.bottom),
        PropValue::Size(a, b) | PropValue::Position(a, b) => format!("{a},{b}"),
        PropValue::IntList(v) => v.iter().map(i32::to_string).collect::<Vec<_>>().join(","),
        PropValue::ColorList(v) => v.iter().map(|c| c.to_hex()).collect::<Vec<_>>().join(","),
        PropValue::Str(s) => s.clone(),
        PropValue::Raw(bytes) => format!("bytes:{}", bytes.len()),
    }
}

fn format_languages(langs: &[u16]) -> String {
    langs
        .iter()
        .map(|l| l.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

// --- machine-readable output -------------------------------------------------

fn print_json(style: &VisualStyle, file: &std::path::Path) {
    let tables = Tables::load();
    let s = &style.stats;
    let mut out = String::new();
    out.push('{');
    out.push_str(&format!("\"path\":{},", quote(&file.display().to_string())));
    out.push_str(&format!("\"platform\":{},", quote(style.platform.as_str())));
    out.push_str("\"stats\":{");
    out.push_str(&format!("\"classes\":{},", s.classes));
    out.push_str(&format!("\"classesWithProperties\":{},", s.classes_with_properties));
    out.push_str(&format!("\"parts\":{},", s.parts));
    out.push_str(&format!("\"states\":{},", s.states));
    out.push_str(&format!("\"properties\":{},", s.properties));
    out.push_str(&format!("\"colors\":{},", s.colors));
    out.push_str(&format!("\"images\":{},", s.images));
    out.push_str(&format!("\"uniqueImages\":{},", s.unique_images));
    out.push_str(&format!("\"enums\":{},", s.enums));
    out.push_str(&format!("\"ints\":{},", s.ints));
    out.push_str(&format!("\"bools\":{},", s.bools));
    out.push_str(&format!("\"strings\":{},", s.strings));
    out.push_str(&format!("\"fonts\":{},", s.fonts));
    out.push_str(&format!("\"margins\":{},", s.margins));
    out.push_str(&format!("\"rects\":{},", s.rects));
    out.push_str(&format!("\"positions\":{},", s.positions));
    out.push_str(&format!("\"lists\":{},", s.lists));
    out.push_str(&format!("\"streams\":{},", s.streams));
    out.push_str(&format!("\"raw\":{},", s.raw));
    out.push_str(&format!("\"droppedUnknownClass\":{},", s.properties_dropped_unknown_class));
    out.push_str(&format!("\"skippedBytes\":{},", s.skipped_bytes));
    out.push_str(&format!("\"skipCount\":{},", s.skip_count));
    out.push_str(&format!("\"parseErrors\":{}", quote_list(&s.parse_errors)));
    out.push_str("},");
    out.push_str("\"classes\":[");
    let mut first_class = true;
    for class in &style.classes {
        if !first_class {
            out.push(',');
        }
        first_class = false;
        out.push('{');
        out.push_str(&format!("\"id\":{},\"name\":{},\"known\":{},", class.id, quote(&class.name), class.known));
        out.push_str("\"parts\":[");
        let mut first_part = true;
        for part in class.parts.values() {
            if !first_part {
                out.push(',');
            }
            first_part = false;
            out.push('{');
            out.push_str(&format!("\"id\":{},\"name\":{},\"states\":[", part.id, quote(&part.name)));
            let mut first_state = true;
            for state in part.states.values() {
                if !first_state {
                    out.push(',');
                }
                first_state = false;
                out.push('{');
                out.push_str(&format!("\"id\":{},\"name\":{},\"properties\":[", state.id, quote(&state.name)));
                let mut first_prop = true;
                for index in &state.properties {
                    if !first_prop {
                        out.push(',');
                    }
                    first_prop = false;
                    let prop = &style.properties[*index];
                    out.push('{');
                    out.push_str(&format!("\"nameId\":{},", prop.header.name_id));
                    out.push_str(&format!(
                        "\"name\":{},",
                        quote(tables.property_name(prop.header.name_id).unwrap_or(""))
                    ));
                    out.push_str(&format!("\"type\":{},", quote(prop.value.type_name())));
                    out.push_str(&format!("\"value\":{},", quote(&json_value(prop, tables))));
                    out.push_str(&format!("\"raw\":{}", quote(&raw_value(prop))));
                    out.push('}');
                }
                out.push_str("]}");
            }
            out.push_str("]}");
        }
        out.push_str("]}");
    }
    out.push_str("]}");
    println!("{out}");
}

fn json_value(prop: &StyleProperty, tables: &Tables) -> String {
    match &prop.value {
        PropValue::Enum(v) => match tables.enum_list_for(prop.header.name_id) {
            Some(list) => match list.iter().find(|e| e.value == *v) {
                Some(e) => e.name.clone(),
                None => v.to_string(),
            },
            None => v.to_string(),
        },
        other => other.display(),
    }
}

fn raw_value(prop: &StyleProperty) -> String {
    match &prop.value {
        PropValue::Int(v) | PropValue::Enum(v) | PropValue::Image(v) | PropValue::FontId(v)
        | PropValue::DiskStream(v) => v.to_string(),
        PropValue::Bool(v) => v.to_string(),
        PropValue::Color(c) => c.to_hex(),
        PropValue::Margins(m) => format!("{},{},{},{}", m.left, m.right, m.top, m.bottom),
        PropValue::Size(a, b) | PropValue::Position(a, b) => format!("{a},{b}"),
        PropValue::Rect(r) => format!("{},{},{},{}", r.left, r.top, r.right, r.bottom),
        PropValue::IntList(v) => v.iter().map(i32::to_string).collect::<Vec<_>>().join(","),
        PropValue::ColorList(v) => v.iter().map(|c| c.to_hex()).collect::<Vec<_>>().join(","),
        PropValue::Str(s) => s.clone(),
        PropValue::Raw(b) => format!("{} bytes", b.len()),
    }
}

fn write_regions_json(scene: &studio_core::render::Scene, kind: &str, path: &std::path::Path) -> Result<(), String> {
    use std::fmt::Write as _;
    let mut out = String::new();
    write!(out, "{{\"scene\":{},\"width\":{},\"height\":{},", quote(kind), scene.canvas.width, scene.canvas.height).unwrap();
    out.push_str("\"regions\":[");
    for (i, region) in scene.regions.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        write!(
            out,
            "{{\"x\":{},\"y\":{},\"w\":{},\"h\":{},\"class\":{},\"part\":{},\"partName\":{},\"state\":{},\"stateName\":{},\"props\":[{}]}}",
            region.rect.left,
            region.rect.top,
            region.rect.width(),
            region.rect.height(),
            quote(&region.class),
            region.part,
            quote(&region.part_name),
            region.state,
            quote(&region.state_name),
            region.props.iter().map(i32::to_string).collect::<Vec<_>>().join(",")
        )
        .unwrap();
    }
    out.push_str("],\"texts\":[");
    for (i, text) in scene.texts.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let align = match text.align {
            studio_core::render::Align::Left => "left",
            studio_core::render::Align::Center => "center",
            studio_core::render::Align::Right => "right",
        };
        write!(
            out,
            "{{\"x\":{},\"y\":{},\"w\":{},\"h\":{},\"text\":{},\"color\":{},\"size\":{},\"bold\":{},\"align\":{},\"class\":{},\"part\":{},\"state\":{}}}",
            text.rect.left,
            text.rect.top,
            text.rect.width(),
            text.rect.height(),
            quote(&text.text),
            quote(&text.color.to_hex()),
            text.size,
            text.bold,
            quote(align),
            text.class.as_ref().map(|c| quote(c)).unwrap_or_else(|| "null".into()),
            text.part.map(|p| p.to_string()).unwrap_or_else(|| "null".into()),
            text.state.map(|s| s.to_string()).unwrap_or_else(|| "null".into()),
        )
        .unwrap();
    }
    out.push_str("]}");
    std::fs::write(path, out).map_err(|e| e.to_string())
}

// --- local preview server ----------------------------------------------------
//
// The Tauri shell and this server share the same UI files and the same JSON
// payload builders (`studio_core::web`). This mode exists because WebView2
// environment creation fails with `os error 5` in some restricted sessions;
// a browser tab needs nothing but TCP.

const UI_INDEX: &str = include_str!("../../../app/ui/index.html");
const UI_APP_JS: &str = include_str!("../../../app/ui/app.js");
const UI_STYLE_CSS: &str = include_str!("../../../app/ui/style.css");
const UI_EXTENSIONS_JS: &str = include_str!("../../../app/ui/extensions.js");

struct LoadedStyle {
    session: studio_core::Session,
}

fn serve(port: u16, initial: Option<PathBuf>) -> Result<(), String> {
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    let state: Arc<Mutex<Option<LoadedStyle>>> = Arc::new(Mutex::new(None));

    let effective_initial = initial.or_else(|| {
        let dir = std::env::var("STUDIO_FIXTURES").unwrap_or_else(|_| "fixtures".to_string());
        let candidates = [
            PathBuf::from(&dir).join("aero-win10.msstyles"),
            PathBuf::from(&dir).join("aero-win11.msstyles"),
            PathBuf::from("themes/NekohaShizuku/NekohaShizuku.msstyles"),
            PathBuf::from(r"C:\Windows\Resources\Themes\aero\aero.msstyles"),
        ];
        candidates.into_iter().find(|p| p.exists())
    });

    if let Some(path) = effective_initial {
        let style = VisualStyle::from_file(&path).map_err(|e| e.to_string())?;
        println!(
            "已默认载入 {}（{}，{} 类 / {} 属性）",
            path.display(),
            style.platform,
            style.stats.classes,
            style.stats.properties
        );
        *state.lock().map_err(|_| "状态锁失效")? = Some(LoadedStyle {
            session: studio_core::Session::new(style, path.display().to_string()),
        });
    }

    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|e| format!("无法监听 127.0.0.1:{port}：{e}"))?;
    println!("预览服务已启动：http://127.0.0.1:{port}/  （Ctrl+C 退出）");

    for stream in listener.incoming().flatten() {
        let state = Arc::clone(&state);
        std::thread::spawn(move || {
            let _ = handle_http(stream, &state);
        });
    }
    Ok(())
}

fn handle_http(
    mut stream: std::net::TcpStream,
    state: &std::sync::Arc<std::sync::Mutex<Option<LoadedStyle>>>,
) -> std::io::Result<()> {
    let (method, target, body) = read_request(&mut stream)?;

    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (target.as_str(), ""),
    };
    let is_post = method == "POST";
    if !is_post && method != "GET" {
        return respond(&mut stream, 405, "text/plain; charset=utf-8", b"method not allowed");
    }

    match path {
        "/" | "/index.html" => respond(&mut stream, 200, "text/html; charset=utf-8", UI_INDEX.as_bytes()),
        "/app.js" => respond(&mut stream, 200, "text/javascript; charset=utf-8", UI_APP_JS.as_bytes()),
        "/style.css" => respond(&mut stream, 200, "text/css; charset=utf-8", UI_STYLE_CSS.as_bytes()),
        "/extensions.js" => respond(&mut stream, 200, "text/javascript; charset=utf-8", UI_EXTENSIONS_JS.as_bytes()),
        "/api/samples" => {
            let dir = std::env::var("STUDIO_FIXTURES").unwrap_or_else(|_| "fixtures".to_string());
            let json = studio_core::web::samples_json(std::path::Path::new(&dir));
            respond(&mut stream, 200, "application/json; charset=utf-8", json.as_bytes())
        }
        "/api/open" => {
            let Some(path) = query_get(query, "path") else {
                return respond(&mut stream, 400, "text/plain; charset=utf-8", "missing path".as_bytes());
            };
            match VisualStyle::from_file(&path) {
                Ok(style) => {
                    let json = studio_core::web::summary_json(&path, &style);
                    match state.lock() {
                        Ok(mut guard) => {
                            *guard = Some(LoadedStyle {
                                session: studio_core::Session::new(style, path),
                            });
                        }
                        Err(_) => {
                            return respond(&mut stream, 500, "text/plain; charset=utf-8", "state lock".as_bytes())
                        }
                    }
                    respond(&mut stream, 200, "application/json; charset=utf-8", json.as_bytes())
                }
                Err(error) => respond(
                    &mut stream,
                    500,
                    "text/plain; charset=utf-8",
                    error.to_string().as_bytes(),
                ),
            }
        }
        "/api/preview" => {
            let guard = match state.lock() {
                Ok(g) => g,
                Err(_) => return respond(&mut stream, 500, "text/plain; charset=utf-8", "state lock".as_bytes()),
            };
            let Some(loaded) = guard.as_ref() else {
                return respond(&mut stream, 409, "text/plain; charset=utf-8", "还没有打开主题".as_bytes());
            };
            let json = loaded.session.payload();
            respond(&mut stream, 200, "application/json; charset=utf-8", json.as_bytes())
        }
        "/api/ui" => {
            let event = query_get(query, "event").unwrap_or_default();
            let x: i32 = query_get(query, "x").and_then(|v| v.parse().ok()).unwrap_or(-1);
            let y: i32 = query_get(query, "y").and_then(|v| v.parse().ok()).unwrap_or(-1);
            let key = query_get(query, "key").unwrap_or_default();
            let state_arg: Option<i32> = query_get(query, "state").and_then(|v| v.parse().ok());
            let scene_arg = query_get(query, "scene");
            let value_arg = query_get(query, "value");
            let delta_arg: Option<i32> = query_get(query, "delta").and_then(|v| v.parse().ok());
            let mut guard = match state.lock() {
                Ok(g) => g,
                Err(_) => return respond(&mut stream, 500, "text/plain; charset=utf-8", "state lock".as_bytes()),
            };
            let Some(loaded) = guard.as_mut() else {
                return respond(&mut stream, 409, "text/plain; charset=utf-8", "还没有打开主题".as_bytes());
            };
            let changed = loaded
                .session
                .event(
                    &event,
                    x,
                    y,
                    &key,
                    state_arg,
                    scene_arg.as_deref(),
                    value_arg.as_deref(),
                    delta_arg,
                );
            let mut json = loaded.session.payload();
            // `changed` lets the UI skip decoding an identical PNG.
            json.insert_str(1, &format!("\"changed\":{changed},"));
            respond(&mut stream, 200, "application/json; charset=utf-8", json.as_bytes())
        }
        "/api/summary" => {
            let guard = match state.lock() {
                Ok(g) => g,
                Err(_) => return respond(&mut stream, 500, "text/plain; charset=utf-8", "state lock".as_bytes()),
            };
            let Some(loaded) = guard.as_ref() else {
                return respond(&mut stream, 409, "text/plain; charset=utf-8", "还没有打开主题".as_bytes());
            };
            let json = studio_core::web::summary_json(&loaded.session.path, &loaded.session.style);
            respond(&mut stream, 200, "application/json; charset=utf-8", json.as_bytes())
        }
        "/api/element_preview" => {
            let class = query_get(query, "class").unwrap_or_default();
            let part: i32 = query_get(query, "part").and_then(|v| v.parse().ok()).unwrap_or(0);
            let state_id: i32 = query_get(query, "stateId").and_then(|v| v.parse().ok()).unwrap_or(0);
            let guard = match state.lock() {
                Ok(g) => g,
                Err(_) => return respond(&mut stream, 500, "text/plain; charset=utf-8", "state lock".as_bytes()),
            };
            let Some(loaded) = guard.as_ref() else {
                return respond(&mut stream, 409, "text/plain; charset=utf-8", "还没有打开主题".as_bytes());
            };
            let json = studio_core::web::element_preview_json(&loaded.session.style, &class, part, state_id);
            respond(&mut stream, 200, "application/json; charset=utf-8", json.as_bytes())
        }
        "/api/render_window" => {
            let scene_name = query_get(query, "scene").unwrap_or_else(|| "controls".to_string());
            let w: Option<i32> = query_get(query, "w").and_then(|v| v.parse().ok());
            let h: Option<i32> = query_get(query, "h").and_then(|v| v.parse().ok());
            let active = query_get(query, "active").map(|v| matches!(v.as_str(), "true" | "1")).unwrap_or(true);
            let maximized = query_get(query, "maximized").map(|v| matches!(v.as_str(), "true" | "1")).unwrap_or(false);
            let guard = match state.lock() {
                Ok(g) => g,
                Err(_) => return respond(&mut stream, 500, "text/plain; charset=utf-8", "state lock".as_bytes()),
            };
            let Some(loaded) = guard.as_ref() else {
                return respond(&mut stream, 409, "text/plain; charset=utf-8", "还没有打开主题".as_bytes());
            };
            let kind = studio_core::SceneKind::from_name(&scene_name);
            let sc = loaded.session.render_detached(kind, w, h, active, maximized);
            match studio_core::web::preview_json(&sc) {
                Ok(json) => respond(&mut stream, 200, "application/json; charset=utf-8", json.as_bytes()),
                Err(e) => respond(&mut stream, 500, "text/plain; charset=utf-8", e.as_bytes()),
            }
        }
        "/api/shell_assets" => {
            let guard = match state.lock() {
                Ok(g) => g,
                Err(_) => return respond(&mut stream, 500, "text/plain; charset=utf-8", "state lock".as_bytes()),
            };
            let Some(loaded) = guard.as_ref() else {
                return respond(&mut stream, 409, "text/plain; charset=utf-8", "还没有打开主题".as_bytes());
            };
            let json = studio_core::web::shell_assets_json(&loaded.session.style, Some(&loaded.session.path));
            respond(&mut stream, 200, "application/json; charset=utf-8", json.as_bytes())
        }
        "/api/props" => {
            let class = query_get(query, "class").unwrap_or_default();
            let part: i32 = query_get(query, "part").and_then(|v| v.parse().ok()).unwrap_or(0);
            let state_id: i32 = query_get(query, "stateId").and_then(|v| v.parse().ok()).unwrap_or(0);
            let guard = match state.lock() {
                Ok(g) => g,
                Err(_) => return respond(&mut stream, 500, "text/plain; charset=utf-8", "state lock".as_bytes()),
            };
            let Some(loaded) = guard.as_ref() else {
                return respond(&mut stream, 409, "text/plain; charset=utf-8", "还没有打开主题".as_bytes());
            };
            let json = studio_core::web::props_json(&loaded.session.style, &class, part, state_id);
            respond(&mut stream, 200, "application/json; charset=utf-8", json.as_bytes())
        }
        "/api/fs" => {
            let path = query_get(query, "path").unwrap_or_default();
            let json = studio_core::fs::list_json(&path);
            respond(&mut stream, 200, "application/json; charset=utf-8", json.as_bytes())
        }
        "/api/images" => {
            let guard = match state.lock() {
                Ok(g) => g,
                Err(_) => return respond(&mut stream, 500, "text/plain; charset=utf-8", "state lock".as_bytes()),
            };
            let Some(loaded) = guard.as_ref() else {
                return respond(&mut stream, 409, "text/plain; charset=utf-8", "还没有打开主题".as_bytes());
            };
            let images = studio_core::images::list_all_images(&loaded.session.style);
            let mut json = String::from("{\"images\":[");
            for (i, meta) in images.iter().enumerate() {
                if i > 0 {
                    json.push(',');
                }
                json.push_str(&format!(
                    "{{\"id\":{},\"kind\":{},\"width\":{},\"height\":{},\"bytes\":{}}}",
                    meta.id,
                    studio_core::web::json_str(meta.kind),
                    meta.width,
                    meta.height,
                    meta.bytes
                ));
            }
            json.push_str("]}");
            respond(&mut stream, 200, "application/json; charset=utf-8", json.as_bytes())
        }
        "/api/image" => {
            let id: i32 = query_get(query, "id").and_then(|v| v.parse().ok()).unwrap_or(-1);
            let kind = query_get(query, "kind").unwrap_or_else(|| "IMAGE".to_string());
            let is_stream = kind.eq_ignore_ascii_case("STREAM");
            let kind_norm = if is_stream { "STREAM" } else { "IMAGE" };
            let guard = match state.lock() {
                Ok(g) => g,
                Err(_) => return respond(&mut stream, 500, "text/plain; charset=utf-8", "state lock".as_bytes()),
            };
            let Some(loaded) = guard.as_ref() else {
                return respond(&mut stream, 409, "text/plain; charset=utf-8", "还没有打开主题".as_bytes());
            };
            let png = if is_stream {
                studio_core::images::stream_png(&loaded.session.style, id)
            } else {
                studio_core::images::image_png(&loaded.session.style, id)
            };
            let Some(png) = png else {
                return respond(&mut stream, 404, "text/plain; charset=utf-8", "没有这张图片".as_bytes());
            };
            let (width, height) = match studio_core::render::decode_png(&png) {
                Ok(bitmap) => (bitmap.width, bitmap.height),
                Err(error) => {
                    return respond(&mut stream, 500, "text/plain; charset=utf-8", error.to_string().as_bytes())
                }
            };
            let usage = studio_core::images::image_usage_json(&loaded.session.style, id, kind_norm);
            let json = format!(
                "{{\"id\":{},\"kind\":{},\"width\":{},\"height\":{},\"png\":\"data:image/png;base64,{}\",\"usage\":{}}}",
                id,
                studio_core::web::json_str(kind_norm),
                width,
                height,
                studio_core::web::base64(&png),
                usage
            );
            respond(&mut stream, 200, "application/json; charset=utf-8", json.as_bytes())
        }
        "/api/image_save" if is_post => {
            let text = String::from_utf8_lossy(&body);
            let Some(id) = json_number(&text, "id") else {
                return respond(&mut stream, 400, "text/plain; charset=utf-8", "missing id".as_bytes());
            };
            let kind = json_string(&text, "kind").unwrap_or_else(|| "IMAGE".to_string());
            let is_stream = kind.eq_ignore_ascii_case("STREAM");
            let Some(data_url) = json_string(&text, "png") else {
                return respond(&mut stream, 400, "text/plain; charset=utf-8", "missing png".as_bytes());
            };
            let base64 = data_url.split_once(',').map(|(_, b)| b).unwrap_or(&data_url);
            let bytes = match studio_core::web::base64_decode(base64) {
                Ok(bytes) => bytes,
                Err(error) => return respond(&mut stream, 400, "text/plain; charset=utf-8", error.as_bytes()),
            };
            let mut guard = match state.lock() {
                Ok(g) => g,
                Err(_) => return respond(&mut stream, 500, "text/plain; charset=utf-8", "state lock".as_bytes()),
            };
            let Some(loaded) = guard.as_mut() else {
                return respond(&mut stream, 409, "text/plain; charset=utf-8", "还没有打开主题".as_bytes());
            };
            let path = std::path::PathBuf::from(&loaded.session.path);
            let save_res = if is_stream {
                let lang = studio_core::images::stream_language(&loaded.session.style, id);
                studio_core::images::save_stream(&path, id, &bytes, lang)
            } else {
                let lang = studio_core::images::image_language(&loaded.session.style, id);
                studio_core::images::save_image(&path, id, &bytes, lang)
            };
            if let Err(error) = save_res {
                return respond(&mut stream, 500, "text/plain; charset=utf-8", error.as_bytes());
            }
            if let Err(error) = loaded.session.reload() {
                return respond(&mut stream, 500, "text/plain; charset=utf-8", error.as_bytes());
            }
            let mut json = loaded.session.payload();
            json.insert_str(1, "\"saved\":true,");
            respond(&mut stream, 200, "application/json; charset=utf-8", json.as_bytes())
        }
        "/api/props_save" if is_post => {
            let text = String::from_utf8_lossy(&body);
            let edits = match studio_core::edit::edits_from_json(&text) {
                Ok(edits) => edits,
                Err(error) => return respond(&mut stream, 400, "text/plain; charset=utf-8", error.as_bytes()),
            };
            let mut guard = match state.lock() {
                Ok(g) => g,
                Err(_) => return respond(&mut stream, 500, "text/plain; charset=utf-8", "state lock".as_bytes()),
            };
            let Some(loaded) = guard.as_mut() else {
                return respond(&mut stream, 409, "text/plain; charset=utf-8", "还没有打开主题".as_bytes());
            };
            match loaded.session.save_properties(&edits) {
                Ok(states) => {
                    let applied: Vec<String> = states.iter().map(i32::to_string).collect();
                    let mut json = loaded.session.payload();
                    json.insert_str(
                        1,
                        &format!("\"saved\":true,\"applied\":[{}],", applied.join(",")),
                    );
                    respond(&mut stream, 200, "application/json; charset=utf-8", json.as_bytes())
                }
                Err(error) => respond(&mut stream, 400, "text/plain; charset=utf-8", error.as_bytes()),
            }
        }
        "/api/export_package" if is_post => {
            let text = String::from_utf8_lossy(&body);
            let parsed = match studio_core::json::parse(&text) {
                Ok(v) => v,
                Err(e) => return respond(&mut stream, 400, "text/plain; charset=utf-8", format!("JSON 解析失败：{e}").as_bytes()),
            };
            let folder_raw = parsed.get("folderName").and_then(|v| v.as_str()).unwrap_or("CustomTheme");
            let folder = studio_core::package::sanitize_name(folder_raw, "CustomTheme");
            let theme_file_raw = parsed.get("themeFileName").and_then(|v| v.as_str()).unwrap_or("");
            let theme_file = if theme_file_raw.trim().is_empty() {
                format!("{folder}.theme")
            } else {
                let s = studio_core::package::sanitize_name(theme_file_raw, &folder);
                if s.to_ascii_lowercase().ends_with(".theme") { s } else { format!("{s}.theme") }
            };
            let theme_content = parsed.get("themeContent").and_then(|v| v.as_str()).unwrap_or("");
            let include_msstyles = parsed.get("includeMsstyles").and_then(|v| v.as_bool()).unwrap_or(true);
            let include_shell_dir = parsed.get("includeShellDir").and_then(|v| v.as_bool()).unwrap_or(true);
            let include_installer = parsed.get("includeInstaller").and_then(|v| v.as_bool()).unwrap_or(false);
            let include_readme = parsed.get("includeReadme").and_then(|v| v.as_bool()).unwrap_or(false);
            let msstyles_name_raw = parsed.get("msstylesName").and_then(|v| v.as_str()).unwrap_or("");

            let mut zb = studio_core::package::ZipBuilder::new();
            if !theme_content.is_empty() {
                let crlf = theme_content.replace("\r\n", "\n").replace('\n', "\r\n");
                zb.add_file(&theme_file, crlf.into_bytes());
            }

            if include_msstyles {
                let ms_path = {
                    let guard = match state.lock() {
                        Ok(g) => g,
                        Err(_) => return respond(&mut stream, 500, "text/plain; charset=utf-8", "state lock".as_bytes()),
                    };
                    guard.as_ref().map(|l| l.session.path.clone())
                };
                if let Some(path_str) = ms_path {
                    if let Ok(bytes) = std::fs::read(&path_str) {
                        let default_name = std::path::Path::new(&path_str)
                            .file_name()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_else(|| format!("{folder}.msstyles"));
                        let name = if msstyles_name_raw.trim().is_empty() {
                            default_name
                        } else {
                            studio_core::package::sanitize_name(msstyles_name_raw, &default_name)
                        };
                        zb.add_file(format!("{folder}/{name}"), bytes);
                    }
                    // Bundle sibling Shell/ (e.g. Shell/NormalColor/shellstyle.dll) and locale .mui dirs
                    // so extracting directly into C:\Windows\Resources\Themes installs the full theme.
                    if include_shell_dir {
                        if let Some(parent) = std::path::Path::new(&path_str).parent() {
                            fn add_dir_recursive(
                                zb: &mut studio_core::package::ZipBuilder,
                                base: &std::path::Path,
                                cur: &std::path::Path,
                                zip_prefix: &str,
                            ) {
                                let Ok(entries) = std::fs::read_dir(cur) else { return };
                                let mut items: Vec<_> = entries.flatten().collect();
                                items.sort_by_key(|e| e.file_name());
                                for entry in items {
                                    let p = entry.path();
                                    if p.is_dir() {
                                        add_dir_recursive(zb, base, &p, zip_prefix);
                                    } else if p.is_file() {
                                        if let (Ok(rel), Ok(data)) = (p.strip_prefix(base), std::fs::read(&p)) {
                                            let rel_str = rel.to_string_lossy().replace('\\', "/");
                                            zb.add_file(format!("{zip_prefix}/{rel_str}"), data);
                                        }
                                    }
                                }
                            }
                            let shell_dir = parent.join("Shell");
                            if shell_dir.is_dir() {
                                add_dir_recursive(&mut zb, parent, &shell_dir, &folder);
                            }
                            if let Ok(entries) = std::fs::read_dir(parent) {
                                for entry in entries.flatten() {
                                    let p = entry.path();
                                    if p.is_dir() {
                                        let dir_name = entry.file_name().to_string_lossy().into_owned();
                                        if dir_name.eq_ignore_ascii_case("en-US") || dir_name.eq_ignore_ascii_case("zh-CN") {
                                            add_dir_recursive(&mut zb, parent, &p, &folder);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if let Some(wp) = parsed.get("wallpaper") {
                if let (Some(fname), Some(data_url)) = (
                    wp.get("filename").and_then(|v| v.as_str()),
                    wp.get("dataUrl").and_then(|v| v.as_str()),
                ) {
                    let b64 = data_url.split_once(',').map(|(_, b)| b).unwrap_or(data_url);
                    if let Ok(bytes) = studio_core::web::base64_decode(b64) {
                        let safe = studio_core::package::sanitize_name(fname, "wallpaper.png");
                        zb.add_file(format!("{folder}/Wallpapers/{safe}"), bytes);
                    }
                }
            }

            if let Some(icons) = parsed.get("icons").and_then(|v| v.as_array()) {
                for icon in icons {
                    if let (Some(fname), Some(data_url)) = (
                        icon.get("filename").and_then(|v| v.as_str()),
                        icon.get("dataUrl").and_then(|v| v.as_str()),
                    ) {
                        let b64 = data_url.split_once(',').map(|(_, b)| b).unwrap_or(data_url);
                        if let Ok(bytes) = studio_core::web::base64_decode(b64) {
                            let safe = studio_core::package::sanitize_name(fname, "icon.ico");
                            zb.add_file(format!("{folder}/Icons/{safe}"), bytes);
                        }
                    }
                }
            }

            let openglass_reg = parsed.get("openglassReg").and_then(|v| v.as_str()).unwrap_or("");
            let has_og = !openglass_reg.trim().is_empty();
            if has_og {
                zb.add_file("OpenGlass.reg", studio_core::package::encode_utf16le_bom_crlf(openglass_reg));
            }

            if include_installer {
                let bat = studio_core::package::generate_install_bat(&folder, &theme_file, has_og);
                zb.add_file("Install_Theme.bat", bat.into_bytes());
            }

            if include_readme {
                let readme = format!(
                    "Windows Theme Package generated by msstyles Studio\r\n\r\n1. Make sure SecureUxTheme or UltraUXThemePatcher is installed on Windows 10/11.\r\n2. Extract {theme_file} and the {folder}\\ folder directly into C:\\Windows\\Resources\\Themes\\.\r\n3. Apply the theme in Settings -> Personalization -> Themes.\r\n"
                );
                zb.add_file("README.txt", readme.into_bytes());
            }

            let zip_bytes = zb.finish();
            let dl_name = format!("{folder}_ThemePack.zip");
            respond_download(&mut stream, "application/zip", &dl_name, &zip_bytes)
        }
        other => respond(&mut stream, 404, "text/plain; charset=utf-8", format!("not found: {other}").as_bytes()),
    }
}

/// Reads one HTTP request (headers + body by Content-Length). The image editor
/// posts PNG data, so the body can be a few megabytes.
fn read_request(stream: &mut std::net::TcpStream) -> std::io::Result<(String, String, Vec<u8>)> {
    use std::io::Read;
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..n]);
        if let Some(pos) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
            let header_len = pos + 4;
            let headers = String::from_utf8_lossy(&buffer[..header_len]).to_string();
            let content_length = headers
                .lines()
                .find_map(|line| {
                    let lower = line.to_ascii_lowercase();
                    lower
                        .strip_prefix("content-length:")
                        .and_then(|value| value.trim().parse::<usize>().ok())
                })
                .unwrap_or(0);
            while buffer.len() < header_len + content_length {
                let n = stream.read(&mut chunk)?;
                if n == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..n]);
            }
            let body = buffer[header_len..].to_vec();
            let line = headers.lines().next().unwrap_or("").to_string();
            let mut parts = line.split_whitespace();
            let method = parts.next().unwrap_or("").to_string();
            let target = parts.next().unwrap_or("/").to_string();
            return Ok((method, target, body));
        }
        if buffer.len() > 16 * 1024 * 1024 {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "request too large"));
        }
    }
    Ok((String::new(), "/".to_string(), Vec::new()))
}

fn json_number(text: &str, key: &str) -> Option<i32> {
    let marker = format!("\"{key}\":");
    let start = text.find(&marker)? + marker.len();
    let rest = text[start..].trim_start();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '-').collect();
    digits.parse().ok()
}

fn json_string(text: &str, key: &str) -> Option<String> {
    let marker = format!("\"{key}\":\"");
    let start = text.find(&marker)? + marker.len();
    let rest = &text[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn respond_download(
    stream: &mut std::net::TcpStream,
    content_type: &str,
    filename: &str,
    body: &[u8],
) -> std::io::Result<()> {
    use std::io::Write;
    let safe_ascii: String = filename
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' })
        .collect();
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Disposition: attachment; filename=\"{safe_ascii}\"\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

fn respond(
    stream: &mut std::net::TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    use std::io::Write;
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        _ => "Internal Server Error",
    };
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

fn query_get(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        let Some((k, v)) = pair.split_once('=') else {
            continue;
        };
        if percent_decode(k) == key {
            return Some(percent_decode(v));
        }
    }
    None
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hi = hex_value(bytes[i + 1]);
                let lo = hex_value(bytes[i + 2]);
                if let (Some(hi), Some(lo)) = (hi, lo) {
                    out.push(hi << 4 | lo);
                    i += 3;
                    continue;
                }
                out.push(b'%');
                i += 1;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn quote_list(items: &[String]) -> String {    let inner: Vec<String> = items.iter().map(|s| quote(s)).collect();
    format!("[{}]", inner.join(","))
}

fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

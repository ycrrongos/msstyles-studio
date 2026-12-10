//! Vista+ (`.msstyles` pack version 4) reader: resource layout, class map,
//! property stream and the derived class/part/state tree.
//!
//! Format facts come from `libmsstyle` (MIT, nptr/msstyleEditor); see
//! `docs/方案.md` §11.2 for the measurements made on real Windows 10/11 files.

pub mod propstream;

use std::collections::BTreeMap;
use std::path::Path;

use studio_pe::{read_resources, ResId, ResourceSet};

use crate::platform::Platform;
use crate::tables::Tables;

use propstream::{parse_stream, PropValue, StyleProperty};

#[derive(Debug)]
pub enum VistaError {
    Io(std::io::Error),
    Pe(studio_pe::PeError),
    /// `CMAP` is missing: this is not a Vista+ visual style.
    MissingClassMap,
    /// `VARIANT/NORMAL` is missing: the file has no property stream.
    MissingVariant,
    /// Fewer than two class names: a stream without classes cannot be indexed.
    EmptyClassMap,
}

impl std::fmt::Display for VistaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VistaError::Io(e) => write!(f, "无法读取文件：{e}"),
            VistaError::Pe(e) => write!(f, "不是 PE 资源文件：{e}"),
            VistaError::MissingClassMap => write!(f, "缺少 CMAP 资源，不是 Vista+ 主题"),
            VistaError::MissingVariant => write!(f, "缺少 VARIANT/NORMAL 属性流"),
            VistaError::EmptyClassMap => write!(f, "CMAP 为空"),
        }
    }
}

impl std::error::Error for VistaError {}

impl From<std::io::Error> for VistaError {
    fn from(e: std::io::Error) -> Self {
        VistaError::Io(e)
    }
}

impl From<studio_pe::PeError> for VistaError {
    fn from(e: studio_pe::PeError) -> Self {
        VistaError::Pe(e)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StyleState {
    pub id: i32,
    pub name: String,
    /// Indices into `VisualStyle::properties`.
    pub properties: Vec<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StylePart {
    pub id: i32,
    pub name: String,
    /// `false` when the upstream table map has no rule for the class, so the
    /// part/state names are `Part N` / `State N` placeholders.
    pub known: bool,
    pub states: BTreeMap<i32, StyleState>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StyleClass {
    pub id: usize,
    pub name: String,
    pub known: bool,
    pub parts: BTreeMap<i32, StylePart>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub classes: usize,
    pub classes_with_properties: usize,
    pub parts: usize,
    pub states: usize,
    pub properties: usize,
    pub properties_dropped_unknown_class: usize,
    pub colors: usize,
    pub images: usize,
    pub enums: usize,
    pub bools: usize,
    pub ints: usize,
    pub strings: usize,
    pub fonts: usize,
    pub margins: usize,
    pub rects: usize,
    pub positions: usize,
    pub streams: usize,
    pub lists: usize,
    pub raw: usize,
    pub unique_images: usize,
    pub skipped_bytes: usize,
    pub skip_count: usize,
    pub parse_errors: Vec<String>,
}

pub struct VisualStyle {
    pub platform: Platform,
    pub classes: Vec<StyleClass>,
    /// Flat list in stream order; parts/states hold indices into it.
    pub properties: Vec<StyleProperty>,
    pub resources: ResourceSet,
    pub stats: Stats,
    /// Languages of the `CMAP` resources that were seen.
    pub cmap_languages: Vec<u16>,
}

impl VisualStyle {
    pub fn from_file(path: impl AsRef<Path>) -> Result<VisualStyle, VistaError> {
        let data = std::fs::read(path)?;
        VisualStyle::from_bytes(&data)
    }

    pub fn from_bytes(data: &[u8]) -> Result<VisualStyle, VistaError> {
        let resources = read_resources(data)?;
        Self::from_resources(resources)
    }

    pub fn from_resources(resources: ResourceSet) -> Result<VisualStyle, VistaError> {
        let cmap_res = resources
            .resources
            .iter()
            .filter(|r| r.kind == ResId::name("CMAP") && r.name == ResId::name("CMAP"))
            .collect::<Vec<_>>();
        if cmap_res.is_empty() {
            return Err(VistaError::MissingClassMap);
        }
        let cmap_languages = cmap_res.iter().map(|r| r.lang).collect();
        let class_names = parse_class_map(&cmap_res[0].data);
        if class_names.is_empty() {
            return Err(VistaError::EmptyClassMap);
        }

        let platform = detect_platform(&class_names);

        let variant = resources
            .resources
            .iter()
            .find(|r| r.kind == ResId::name("VARIANT") && r.name == ResId::name("NORMAL"))
            .ok_or(VistaError::MissingVariant)?;
        let parsed = parse_stream(&variant.data);

        let mut style = VisualStyle {
            platform,
            classes: class_names
                .iter()
                .enumerate()
                .map(|(id, name)| StyleClass {
                    id,
                    name: name.clone(),
                    known: false,
                    parts: BTreeMap::new(),
                })
                .collect(),
            properties: Vec::with_capacity(parsed.properties.len()),
            resources,
            stats: Stats::default(),
            cmap_languages,
        };

        style.stats.classes = style.classes.len();
        style.stats.skipped_bytes = parsed.skipped_bytes;
        style.stats.skip_count = parsed.skip_count;
        style.stats.parse_errors = parsed.errors;

        style.build_tree(parsed.properties);
        Ok(style)
    }

    fn build_tree(&mut self, properties: Vec<StyleProperty>) {
        let tables = Tables::load();
        self.attach_known_parts(tables);

        for prop in properties {
            let class_id = prop.header.class_id;
            let class = match self.classes.get_mut(class_id as usize) {
                Some(c) => c,
                None => {
                    self.stats.properties_dropped_unknown_class += 1;
                    continue;
                }
            };

            count_property(&mut self.stats, &prop.value);

            let part = class
                .parts
                .entry(prop.header.part_id)
                .or_insert_with(|| StylePart {
                    id: prop.header.part_id,
                    name: format!("Part {}", prop.header.part_id),
                    known: false,
                    states: BTreeMap::new(),
                });
            let state = part
                .states
                .entry(prop.header.state_id)
                .or_insert_with(|| StyleState {
                    id: prop.header.state_id,
                    name: format!("State {}", prop.header.state_id),
                    properties: Vec::new(),
                });

            let index = self.properties.len();
            self.properties.push(prop);
            state.properties.push(index);
        }

        // Counts after the tree exists.
        self.stats.properties = self.properties.len();
        let mut unique_images = std::collections::BTreeSet::new();
        for p in &self.properties {
            if let PropValue::Image(id) = p.value {
                unique_images.insert(id);
            }
        }
        self.stats.unique_images = unique_images.len();

        let mut parts = 0;
        let mut states = 0;
        let mut with_props = 0;
        for c in &self.classes {
            if !c.parts.is_empty() {
                with_props += 1;
            }
            parts += c.parts.len();
            for p in c.parts.values() {
                states += p.states.len();
            }
        }
        self.stats.parts = parts;
        self.stats.states = states;
        self.stats.classes_with_properties = with_props;
    }

    /// Fills part/state ids and names from the exported `msstyleEditor` tables.
    fn attach_known_parts(&mut self, tables: &Tables) {
        for class in &mut self.classes {
            let Some(parts) = tables.parts_for_class(&class.name, self.platform) else {
                continue;
            };
            class.known = true;
            for part_entry in parts {
                let mut states = BTreeMap::new();
                if let Some(list) = tables.states_of(part_entry) {
                    for state in list {
                        states.insert(
                            state.value,
                            StyleState {
                                id: state.value,
                                name: state.name.clone(),
                                properties: Vec::new(),
                            },
                        );
                    }
                }
                class.parts.insert(
                    part_entry.id,
                    StylePart {
                        id: part_entry.id,
                        name: part_entry.name.clone(),
                        known: true,
                        states,
                    },
                );
            }
        }
    }

    /// Image resource bytes by numeric id (`IMAGEFILE` / `IMAGEFILE1` values).
    /// Vista+ stores these as ordinal resource ids, not names.
    pub fn image(&self, id: i32) -> Option<&[u8]> {
        self.numeric_resource("IMAGE", id)
    }

    /// Atlas (`STREAM`) bytes by id (`DISKSTREAM` values).
    pub fn stream(&self, id: i32) -> Option<&[u8]> {
        self.numeric_resource("STREAM", id)
    }

    fn numeric_resource(&self, kind: &str, id: i32) -> Option<&[u8]> {
        if id < 0 || id > u16::MAX as i32 {
            return None;
        }
        let kind_id = ResId::name(kind);
        let ordinal = ResId::Id(id as u16);
        if let Some(r) = self.resources.get(&kind_id, &ordinal) {
            return Some(r.data.as_slice());
        }
        // Some vendor themes store numeric names as strings.
        self.resources
            .get(&kind_id, &ResId::Name(id.to_string()))
            .map(|r| r.data.as_slice())
    }

    /// Looks up the single property of a class/part/state, if present.
    pub fn property(&self, class: &str, part: i32, state: i32, name_id: i32) -> Option<&StyleProperty> {
        let class = self.class_by_name(class)?;
        let part = class.parts.get(&part)?;
        let state = part.states.get(&state)?;
        state
            .properties
            .iter()
            .map(|i| &self.properties[*i])
            .find(|p| p.header.name_id == name_id)
    }

    pub fn class_by_name(&self, name: &str) -> Option<&StyleClass> {
        self.classes.iter().find(|c| c.name == name)
    }

    /// Effective properties for a part/state, with the same fallback chain the
    /// renderer uses: class part 0/state 0 → part state 0 → requested state.
    /// The returned `source` says which level supplied the value, which is what
    /// the inspector shows as "inherited from".
    pub fn effective_props(
        &self,
        class: &str,
        part_id: i32,
        state_id: i32,
    ) -> Vec<(&StyleProperty, PropSource)> {
        let Some(class) = self.class_by_name(class) else {
            return Vec::new();
        };
        let Some(part) = class.parts.get(&part_id) else {
            return Vec::new();
        };
        let mut merged: BTreeMap<i32, (&StyleProperty, PropSource)> = BTreeMap::new();
        if let Some(common) = class.parts.get(&0).and_then(|p| p.states.get(&0)) {
            for index in &common.properties {
                let prop = &self.properties[*index];
                merged.insert(prop.header.name_id, (prop, PropSource::Class));
            }
        }
        if let Some(part_common) = part.states.get(&0) {
            for index in &part_common.properties {
                let prop = &self.properties[*index];
                merged.insert(prop.header.name_id, (prop, PropSource::Part));
            }
        }
        if let Some(state) = part.states.get(&state_id) {
            for index in &state.properties {
                let prop = &self.properties[*index];
                merged.insert(prop.header.name_id, (prop, PropSource::State));
            }
        }
        merged.into_values().collect()
    }

    /// Effective property map, convenient for the renderer.
    pub fn effective_prop_map(
        &self,
        class: &str,
        part_id: i32,
        state_id: i32,
    ) -> BTreeMap<i32, &StyleProperty> {
        self.effective_props(class, part_id, state_id)
            .into_iter()
            .map(|(prop, _)| (prop.header.name_id, prop))
            .collect()
    }

    pub fn resource_summary(&self) -> Vec<(String, usize)> {
        let mut map: BTreeMap<String, usize> = BTreeMap::new();
        for r in &self.resources.resources {
            *map.entry(r.kind.to_string()).or_default() += 1;
        }
        map.into_iter().collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropSource {
    /// Inherited from the class' part 0 / state 0 ("Common Properties").
    Class,
    /// Inherited from the part's state 0 ("Common").
    Part,
    /// Defined on the requested state itself.
    State,
}

impl PropSource {
    pub fn as_str(self) -> &'static str {
        match self {
            PropSource::Class => "class",
            PropSource::Part => "part",
            PropSource::State => "state",
        }
    }
}

fn count_property(stats: &mut Stats, value: &PropValue) {
    match value {
        PropValue::Enum(_) => stats.enums += 1,
        PropValue::Int(_) => stats.ints += 1,
        PropValue::Bool(_) => stats.bools += 1,
        PropValue::Color(_) => stats.colors += 1,
        PropValue::Margins(_) => stats.margins += 1,
        PropValue::Image(_) => stats.images += 1,
        PropValue::Size(..) | PropValue::Position(..) => stats.positions += 1,
        PropValue::Rect(_) => stats.rects += 1,
        PropValue::FontId(_) => stats.fonts += 1,
        PropValue::IntList(_) | PropValue::ColorList(_) => stats.lists += 1,
        PropValue::Str(_) => stats.strings += 1,
        PropValue::DiskStream(_) => stats.streams += 1,
        PropValue::Raw(_) => stats.raw += 1,
    }
}

/// Splits the UTF-16LE, NUL-separated class map exactly like the reference
/// implementation (`VisualStyle.LoadClassmap`).
pub fn parse_class_map(data: &[u8]) -> Vec<String> {
    let mut names = Vec::new();
    let mut first = 0usize;
    let mut i = 0usize;
    while i + 1 < data.len() {
        if data[i] == 0 && data[i + 1] == 0 {
            if i - first > 2 {
                let units: Vec<u16> = data[first..i]
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                names.push(String::from_utf16_lossy(&units));
            }
            first = i + 2;
        }
        i += 2;
    }
    names
}

/// Mirrors `VisualStyle.DeterminePlatform` (MIT, nptr/msstyleEditor).
pub fn detect_platform(class_names: &[String]) -> Platform {
    let mut found_dwm_touch = false;
    let mut found_dwm_pen = false;
    let mut found_w8_taskband = false;
    let mut found_vista_query_builder = false;
    let mut found_taskband2_light = false;

    for name in class_names {
        match name.as_str() {
            "DWMTouch" => found_dwm_touch = true,
            "DWMPen" => found_dwm_pen = true,
            "W8::TaskbandExtendedUI" => found_w8_taskband = true,
            "QueryBuilder" => found_vista_query_builder = true,
            "DarkMode::TaskManager" => found_taskband2_light = true,
            _ => {}
        }
    }

    if found_taskband2_light {
        Platform::Win11
    } else if found_w8_taskband {
        Platform::Win81
    } else if found_dwm_touch || found_dwm_pen {
        Platform::Win10
    } else if found_vista_query_builder {
        Platform::Vista
    } else {
        Platform::Win7
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_class_map_on_nul() {
        let mut data = Vec::new();
        for name in ["Window", "Button", "colorvariant.NormalColor"] {
            for unit in name.encode_utf16() {
                data.extend_from_slice(&unit.to_le_bytes());
            }
            data.extend_from_slice(&[0, 0]);
        }
        assert_eq!(
            parse_class_map(&data),
            vec!["Window", "Button", "colorvariant.NormalColor"]
        );
    }

    #[test]
    fn empty_class_map_is_empty() {
        assert!(parse_class_map(&[]).is_empty());
        assert!(parse_class_map(&[0, 0, 0, 0]).is_empty());
    }

    #[test]
    fn platform_detection_priority_matches_reference() {
        let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(detect_platform(&names(&["QueryBuilder"])), Platform::Vista);
        assert_eq!(detect_platform(&names(&["DWMTouch"])), Platform::Win10);
        assert_eq!(detect_platform(&names(&["W8::TaskbandExtendedUI"])), Platform::Win81);
        assert_eq!(
            detect_platform(&names(&["W8::TaskbandExtendedUI", "DarkMode::TaskManager"])),
            Platform::Win11
        );
        assert_eq!(detect_platform(&names(&["Window"])), Platform::Win7);
    }
}

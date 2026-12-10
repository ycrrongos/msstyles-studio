//! Static lookup tables exported from `msstyleEditor`'s `libmsstyle` (MIT).
//!
//! `data/tables.json` is produced by `tools/export-tables/` from the upstream
//! C# sources; we never hand-copy part/state/property names. The JSON is 330 KB
//! and parsed once per process.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::json::{self, Json};
use crate::platform::Platform;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PropertyInfo {
    pub id: i32,
    pub name: String,
    pub type_id: i32,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnumEntry {
    pub value: i32,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateEntry {
    pub value: i32,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StatesRef {
    /// Name of a list in `Tables::state_lists`.
    Named(String),
    /// Ad-hoc list that is not a named field in `VisualStyleStateMap.cs`.
    Inline(Vec<StateEntry>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartEntry {
    pub id: i32,
    pub name: String,
    pub states: Option<StatesRef>,
}

pub struct Tables {
    pub identifiers: HashMap<String, i32>,
    pub properties: HashMap<i32, PropertyInfo>,
    pub property_enums: HashMap<i32, String>,
    pub enum_lists: HashMap<String, Vec<EnumEntry>>,
    pub state_lists: HashMap<String, Vec<StateEntry>>,
    part_lists: HashMap<String, Vec<PartEntry>>,
    /// (class name, platform) -> name of the part list in `part_lists`.
    class_parts: HashMap<(String, Platform), String>,
}

impl Tables {
    /// Parses the embedded table export. Panics only if the checked-in JSON is
    /// corrupt, which the unit tests catch first.
    pub fn load() -> &'static Tables {
        static TABLES: OnceLock<Tables> = OnceLock::new();
        TABLES.get_or_init(|| Tables::from_json_str(include_str!("../data/tables.json")).expect("embedded tables.json is valid"))
    }

    pub fn from_json_str(text: &str) -> Result<Tables, String> {
        let root = json::parse(text).map_err(|e| e.to_string())?;
        let mut tables = Tables {
            identifiers: HashMap::new(),
            properties: HashMap::new(),
            property_enums: HashMap::new(),
            enum_lists: HashMap::new(),
            state_lists: HashMap::new(),
            part_lists: HashMap::new(),
            class_parts: HashMap::new(),
        };

        if let Some(items) = root.get("identifiers").and_then(Json::as_array) {
            for item in items {
                let name = item.get("name").and_then(Json::as_str).unwrap_or("");
                let value = item.get("value").and_then(Json::as_i64).unwrap_or(0) as i32;
                tables.identifiers.insert(name.to_string(), value);
            }
        }

        if let Some(items) = root.get("properties").and_then(Json::as_array) {
            for item in items {
                let id = item.get("id").and_then(Json::as_i64).unwrap_or(0) as i32;
                tables.properties.insert(
                    id,
                    PropertyInfo {
                        id,
                        name: item.get("name").and_then(Json::as_str).unwrap_or("").to_string(),
                        type_id: item.get("typeId").and_then(Json::as_i64).unwrap_or(0) as i32,
                        description: item
                            .get("description")
                            .and_then(Json::as_str)
                            .unwrap_or("")
                            .to_string(),
                    },
                );
            }
        }

        if let Some(items) = root.get("propertyEnums").and_then(Json::as_array) {
            for item in items {
                let id = item.get("propertyId").and_then(Json::as_i64).unwrap_or(0) as i32;
                if let Some(list) = item.get("enumList").and_then(Json::as_str) {
                    tables.property_enums.insert(id, list.to_string());
                }
            }
        }

        if let Some(Json::Object(entries)) = root.get("enums") {
            for (name, list) in entries {
                tables.enum_lists.insert(name.clone(), enum_entries(list));
            }
        }

        if let Some(Json::Object(entries)) = root.get("states") {
            for (name, list) in entries {
                tables.state_lists.insert(name.clone(), state_entries(list));
            }
        }

        if let Some(Json::Object(entries)) = root.get("parts") {
            for (name, list) in entries {
                let mut parts = Vec::new();
                if let Some(items) = list.as_array() {
                    for item in items {
                        let id = item.get("id").and_then(Json::as_i64).unwrap_or(0) as i32;
                        let part_name = item.get("name").and_then(Json::as_str).unwrap_or("").to_string();
                        let states = match item.get("states") {
                            Some(Json::Str(s)) => Some(StatesRef::Named(s.clone())),
                            Some(Json::Array(_)) => Some(StatesRef::Inline(state_entries(item.get("states").unwrap()))),
                            _ => None,
                        };
                        parts.push(PartEntry {
                            id,
                            name: part_name,
                            states,
                        });
                    }
                }
                tables.part_lists.insert(name.clone(), parts);
            }
        }

        if let Some(items) = root.get("classParts").and_then(Json::as_array) {
            for item in items {
                let class = item.get("class").and_then(Json::as_str).unwrap_or("").to_string();
                let platform = item
                    .get("platform")
                    .and_then(Json::as_str)
                    .and_then(Platform::from_name);
                let parts = item.get("parts").and_then(Json::as_str);
                if let (Some(platform), Some(parts)) = (platform, parts) {
                    // First occurrence wins; the export has one row per pair.
                    tables
                        .class_parts
                        .entry((class, platform))
                        .or_insert_with(|| parts.to_string());
                }
            }
        }

        Ok(tables)
    }

    pub fn property(&self, id: i32) -> Option<&PropertyInfo> {
        self.properties.get(&id)
    }

    /// Property name from the exported map, falling back to the identifiers
    /// table (which also contains the type ids and global segment names).
    pub fn property_name(&self, id: i32) -> Option<&str> {
        if let Some(info) = self.properties.get(&id) {
            return Some(info.name.as_str());
        }
        self.identifiers
            .iter()
            .find(|(_, v)| **v == id)
            .map(|(k, _)| k.as_str())
    }

    pub fn enum_list_for(&self, property_id: i32) -> Option<&Vec<EnumEntry>> {
        self.property_enums
            .get(&property_id)
            .and_then(|name| self.enum_lists.get(name))
    }

    /// Parts of a class for a platform generation. `None` means the upstream
    /// table map has no rule for this class name (e.g. a vendor-specific class),
    /// in which case the caller shows `Part N` placeholders.
    pub fn parts_for_class(&self, class: &str, platform: Platform) -> Option<&[PartEntry]> {
        let list_name = self.class_parts.get(&(class.to_string(), platform))?;
        self.part_lists.get(list_name).map(|v| v.as_slice())
    }

    pub fn part(&self, class: &str, platform: Platform, part_id: i32) -> Option<&PartEntry> {
        self.parts_for_class(class, platform)?
            .iter()
            .find(|p| p.id == part_id)
    }

    pub fn state_name(&self, class: &str, platform: Platform, part_id: i32, state_id: i32) -> Option<&str> {
        let part = self.part(class, platform, part_id)?;
        self.states_of(part)?.iter().find(|s| s.value == state_id).map(|s| s.name.as_str())
    }

    pub fn states_of<'a>(&'a self, part: &'a PartEntry) -> Option<&'a [StateEntry]> {
        match &part.states {
            Some(StatesRef::Named(name)) => self.state_lists.get(name).map(|v| v.as_slice()),
            Some(StatesRef::Inline(list)) => Some(list.as_slice()),
            None => None,
        }
    }

    pub fn platform_count(&self) -> usize {
        Platform::ALL.len()
    }
}

fn enum_entries(value: &Json) -> Vec<EnumEntry> {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|item| EnumEntry {
                    value: item.get("value").and_then(Json::as_i64).unwrap_or(0) as i32,
                    name: item.get("name").and_then(Json::as_str).unwrap_or("").to_string(),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn state_entries(value: &Json) -> Vec<StateEntry> {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|item| StateEntry {
                    value: item.get("value").and_then(Json::as_i64).unwrap_or(0) as i32,
                    name: item.get("name").and_then(Json::as_str).unwrap_or("").to_string(),
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_and_resolves_common_tables() {
        let t = Tables::load();
        assert_eq!(t.property(4001).map(|p| p.name.as_str()), Some("BGTYPE"));
        assert_eq!(t.property(4001).map(|p| p.type_id), Some(200));
        let enums = t.enum_list_for(4001).expect("BGTYPE has an enum list");
        assert!(enums.iter().any(|e| e.name == "IMAGEFILE"));

        let parts = t.parts_for_class("Button", Platform::Win11).expect("Button parts");
        assert!(parts.iter().any(|p| p.name == "PUSHBUTTON"));
        let part = t.part("Button", Platform::Win11, 1).unwrap();
        assert_eq!(part.name, "PUSHBUTTON");
        assert!(t.states_of(part).unwrap().iter().any(|s| s.name == "PRESSED"));
    }

    #[test]
    fn unknown_class_has_no_parts() {
        let t = Tables::load();
        assert!(t.parts_for_class("SomeVendor::ClassNotInMsstyleEditor", Platform::Win11).is_none());
    }
}

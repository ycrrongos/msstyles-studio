use std::fmt;

/// Platform generation of a visual style. The order matters: it is used to
/// pick the most specific table when a class exists in several generations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Platform {
    Vista,
    Win7,
    Win8,
    Win81,
    Win10,
    Win11,
}

impl Platform {
    pub const ALL: [Platform; 6] = [
        Platform::Vista,
        Platform::Win7,
        Platform::Win8,
        Platform::Win81,
        Platform::Win10,
        Platform::Win11,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Platform::Vista => "Vista",
            Platform::Win7 => "Win7",
            Platform::Win8 => "Win8",
            Platform::Win81 => "Win81",
            Platform::Win10 => "Win10",
            Platform::Win11 => "Win11",
        }
    }

    pub fn from_name(name: &str) -> Option<Platform> {
        Platform::ALL.into_iter().find(|p| p.as_str() == name)
    }
}

impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

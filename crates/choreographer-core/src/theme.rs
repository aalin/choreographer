//! The setting that says which color theme is used. It has the same form in both settings files.

use serde::de::{Error, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use std::fmt;

/// The themes are named by their IDs. Only clients know which ones exist, because the user can
/// define more.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(untagged)]
pub enum ThemeSetting {
    One(String),
    /// The background of the screen decides.
    Both {
        light: String,
        dark: String,
    },
}

const FORMS: &str =
    "theme = \"nord\" or theme = { light = \"gruvbox-light\", dark = \"gruvbox-dark\" }";

impl ThemeSetting {
    /// The line for a settings file.
    pub fn line(&self) -> String {
        // A text in JSON is one in TOML, too.
        let quoted = |id: &String| serde_json::Value::from(id.as_str()).to_string();
        match self {
            Self::One(id) => format!("theme = {}", quoted(id)),
            Self::Both { light, dark } => format!(
                "theme = {{ light = {}, dark = {} }}",
                quoted(light),
                quoted(dark)
            ),
        }
    }

    /// The names in it, each once.
    pub fn names(&self) -> Vec<&str> {
        match self {
            Self::Both { light, dark } if light != dark => vec![light, dark],
            Self::One(id) | Self::Both { light: id, .. } => vec![id],
        }
    }
}

/// Written by hand, because the message for an untagged enum does not say what is possible.
impl<'de> Deserialize<'de> for ThemeSetting {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Forms;

        impl<'de> Visitor<'de> for Forms {
            type Value = ThemeSetting;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(FORMS)
            }

            fn visit_str<E: Error>(self, id: &str) -> Result<ThemeSetting, E> {
                Ok(ThemeSetting::One(id.into()))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<ThemeSetting, A::Error> {
                let wrong = || A::Error::custom(format!("expected {FORMS}"));
                let (mut light, mut dark) = (None, None);
                while let Some(key) = map.next_key::<String>()? {
                    let place = match key.as_str() {
                        "light" => &mut light,
                        "dark" => &mut dark,
                        _ => return Err(wrong()),
                    };
                    *place = Some(map.next_value::<String>().map_err(|_| wrong())?);
                }
                match (light, dark) {
                    (Some(light), Some(dark)) => Ok(ThemeSetting::Both { light, dark }),
                    _ => Err(wrong()),
                }
            }
        }

        deserializer.deserialize_any(Forms)
    }
}

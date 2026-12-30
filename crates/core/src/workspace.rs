//! What is being prepared: parts, choices, and changed settings.

use std::collections::BTreeMap;

use buse_slicer::Quality;
use buse_slicer::settings::{self, Overrides};
use serde::{Deserialize, Serialize};

use crate::mesh::Bounds;
use crate::plate::{self, Transform};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: u32,
    pub name: String,
    /// Hash of the shape.
    pub model: String,
    pub transform: Transform,
    /// Once placed.
    pub bounds: Bounds,
}

/// How the part holds on the plate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Hold {
    #[default]
    Auto,
    Brim,
}

/// Where a file came from. Written by a web page: never trusted, only shown.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Source {
    pub site: Option<String>,
    pub url: Option<String>,
}

impl Source {
    pub fn checked(self) -> Self {
        let short = |text: String| -> String {
            let text = text.chars().filter(|c| !c.is_control()).take(500);
            text.collect()
        };
        Self {
            site: self.site.map(short),
            url: self
                .url
                .map(short)
                .filter(|url| url.starts_with("https://") || url.starts_with("http://")),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Workspace {
    pub items: Vec<Item>,
    pub quality: Quality,
    pub hold: Hold,
    /// Settings that came with the file.
    pub from_file: Overrides,
    /// Settings changed by hand.
    pub changed: Overrides,
    pub source: Option<Source>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    File,
    Hand,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Change {
    pub key: String,
    pub value: String,
    pub origin: Origin,
}

impl Workspace {
    pub fn fits(&self) -> bool {
        self.items.iter().all(|item| plate::fits(&item.bounds))
    }

    pub fn next_id(&self) -> u32 {
        self.items.iter().map(|item| item.id).max().unwrap_or(0) + 1
    }

    /// The name of the print: its first part, and how many others.
    pub fn title(&self) -> String {
        let name = self.items.first().map_or("Buse", |item| &item.name);
        let name: String = name.chars().take(60).collect();
        match self.items.len() {
            0 | 1 => name,
            count => format!("{name} +{}", count - 1),
        }
    }

    /// Everything that differs from the chosen quality.
    pub fn overrides(&self) -> Overrides {
        let mut overrides = self.from_file.clone();
        if self.hold == Hold::Brim {
            overrides.insert("brim_type".into(), "outer_only".into());
        }
        overrides.extend(self.changed.clone());
        overrides
    }

    pub fn changes(&self) -> Vec<Change> {
        let mut changes: BTreeMap<_, _> = self
            .from_file
            .iter()
            .map(|(key, value)| (key, (value, Origin::File)))
            .collect();
        let by_hand = self.changed.iter();
        changes.extend(by_hand.map(|(key, value)| (key, (value, Origin::Hand))));
        changes
            .into_iter()
            .map(|(key, (value, origin))| Change {
                key: key.clone(),
                value: value.clone(),
                origin,
            })
            .collect()
    }

    /// Choosing a quality wins over what the file or an earlier change said about it.
    pub fn set_quality(&mut self, quality: Quality) {
        self.quality = quality;
        let all = Quality::ALL.map(settings::defaults);
        let decided = |key: &String| all.iter().any(|defaults| defaults[key] != all[0][key]);
        self.from_file.retain(|key, _| !decided(key));
        self.changed.retain(|key, _| !decided(key));
    }

    /// Changes one setting, or puts it back when `value` is `None`.
    pub fn set(&mut self, key: &str, value: Option<String>) -> bool {
        match value {
            None => {
                self.changed.remove(key);
                self.from_file.remove(key);
            }
            Some(value) if !settings::accepts(key, &value) => return false,
            Some(value) => {
                let is_default = settings::defaults(self.quality)[key] == value;
                if is_default {
                    self.from_file.remove(key);
                    self.changed.remove(key);
                } else {
                    self.changed.insert(key.to_owned(), value);
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quality_replaces_what_the_file_said_about_it() {
        let mut workspace = Workspace::default();
        workspace
            .from_file
            .insert("layer_height".into(), "0.16".into());
        workspace
            .from_file
            .insert("enable_support".into(), "1".into());
        workspace.set_quality(Quality::Strong);
        let overrides = workspace.overrides();
        assert_eq!(overrides.len(), 1);
        assert_eq!(overrides["enable_support"], "1");
    }

    #[test]
    fn each_change_can_be_undone() {
        let mut workspace = Workspace::default();
        assert!(workspace.set("wall_loops", Some("6".into())));
        assert!(!workspace.set("wall_loops", Some("600".into())));
        assert!(!workspace.set("post_process", Some("x".into())));
        assert_eq!(workspace.changes().len(), 1);
        workspace.set("wall_loops", None);
        assert_eq!(workspace.changes(), []);
        workspace.set("wall_loops", Some("6".into()));
        workspace.set("wall_loops", Some("2".into()));
        assert_eq!(workspace.changes(), []);
    }

    #[test]
    fn links_that_are_not_web_pages_are_dropped() {
        let source = Source {
            site: Some("a\nb".into()),
            url: Some("javascript:alert(1)".into()),
        };
        let source = source.checked();
        assert_eq!(source.site.as_deref(), Some("ab"));
        assert_eq!(source.url, None);
    }
}

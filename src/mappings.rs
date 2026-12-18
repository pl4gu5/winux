use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

use crate::path::to_windows_path;

pub const DEFAULT_MAPPINGS_TOML: &str = include_str!("../config/mappings.toml");

#[derive(Debug, Clone, Deserialize)]
pub struct CommandMapping {
    pub target: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub default_args: Vec<String>,
    #[serde(default)]
    pub flags: BTreeMap<String, String>,
    #[serde(default)]
    pub subcommands: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct MappingTable {
    #[serde(default)]
    pub commands: BTreeMap<String, CommandMapping>,
}

impl MappingTable {
    pub fn load_default() -> Self {
        toml::from_str(DEFAULT_MAPPINGS_TOML).unwrap_or_default()
    }

    pub fn load_default_and_user(cwd: &Path, home: &str) -> Self {
        let mut table = Self::load_default();
        let candidates = [
            to_windows_path("~/.config/winux/mappings.toml", cwd, home),
            to_windows_path("~/.config/winux/mappings.json", cwd, home),
        ];
        for path in candidates {
            if let Ok(content) = std::fs::read_to_string(&path) {
                let parsed: Option<MappingTable> = if path.extension().and_then(|s| s.to_str()) == Some("json") {
                    serde_json::from_str(&content).ok()
                } else {
                    toml::from_str(&content).ok()
                };
                if let Some(user_table) = parsed {
                    for (k, v) in user_table.commands {
                        table.commands.insert(k, v);
                    }
                }
            }
        }
        table
    }

    pub fn get(&self, name: &str) -> Option<&CommandMapping> {
        self.commands.get(name)
    }

    /// Translates Linux args into Windows target args using explicit mapping rules.
    pub fn translate_args(&self, name: &str, args: &[String]) -> Option<(String, Vec<String>)> {
        let mapping = self.commands.get(name)?;
        let mut out = Vec::new();

        if args.is_empty() {
            out.extend(mapping.default_args.clone());
            return Some((mapping.target.clone(), out));
        }

        // Handle subcommand map (e.g. `ip addr`)
        let mut start_idx = 0;
        if let Some(sub_args) = mapping.subcommands.get(&args[0]) {
            out.extend(sub_args.clone());
            start_idx = 1;
        } else if !mapping.default_args.is_empty() && name != "ifconfig" {
            // For commands like `open`/`xdg-open`, keep default prefix args
            out.extend(mapping.default_args.clone());
        }

        for arg in &args[start_idx..] {
            if let Some(mapped) = mapping.flags.get(arg) {
                for tok in mapped.split_whitespace() {
                    out.push(tok.to_string());
                }
            } else if arg.starts_with('-') && arg.len() > 2 && !arg.starts_with("--") {
                // Combined short flags like -tuln
                let chars: Vec<char> = arg[1..].chars().collect();
                let all_mapped = chars.iter().all(|c| mapping.flags.contains_key(&format!("-{}", c)));
                if all_mapped {
                    for c in chars {
                        if let Some(mapped) = mapping.flags.get(&format!("-{}", c)) {
                            for tok in mapped.split_whitespace() {
                                out.push(tok.to_string());
                            }
                        }
                    }
                } else {
                    out.push(arg.clone());
                }
            } else {
                out.push(arg.clone());
            }
        }

        Some((mapping.target.clone(), out))
    }
}

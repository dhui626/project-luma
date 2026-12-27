use crate::config::{AutoDecisions, DevelopmentConfig, RenderingMode};
use crate::error::{LumaError, Result};
use crate::{ENGINE_VERSION, RECIPE_SCHEMA_VERSION};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// A reusable artistic Preset that retains per-image automatic adaptation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preset {
    pub schema_version: u32,
    pub name: String,
    pub description: String,
    pub mode: RenderingMode,
    pub strength: f32,
    pub adjustments: crate::config::Adjustments,
    #[serde(default)]
    pub global_only: bool,
    #[serde(default)]
    pub tone_map: Option<crate::config::ToneMapAlgorithm>,
}

impl Preset {
    pub fn apply_to(&self, cfg: &mut DevelopmentConfig) {
        cfg.mode = self.mode;
        cfg.adjustments = self.adjustments.clone();
        cfg.adjustments.strength = self.strength;
        cfg.global_only = self.global_only;
        if let Some(tm) = self.tone_map {
            cfg.tone_map = tm;
        }
        cfg.auto_enabled = true;
        cfg.use_resolved_auto = false;
    }

    pub fn from_toml_file(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let preset: Preset = toml::from_str(&content)
            .map_err(|e| LumaError::Recipe(format!("Failed to parse preset {}: {e}", path.display())))?;
        if preset.schema_version > RECIPE_SCHEMA_VERSION {
            return Err(LumaError::Recipe(format!(
                "Preset schema v{} is newer than supported v{}",
                preset.schema_version, RECIPE_SCHEMA_VERSION
            )));
        }
        Ok(preset)
    }

    /// Standard platform-appropriate user & system preset directories (XDG Base Directory on Linux).
    pub fn user_presets_dirs() -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            if !xdg.is_empty() {
                dirs.push(PathBuf::from(xdg).join("luma").join("presets"));
            }
        }
        if let Some(home) = std::env::var_os("HOME") {
            if !home.is_empty() {
                let h = PathBuf::from(home);
                let xdg_default = h.join(".config").join("luma").join("presets");
                if !dirs.contains(&xdg_default) {
                    dirs.push(xdg_default);
                }
                #[cfg(target_os = "macos")]
                {
                    dirs.push(
                        h.join("Library")
                            .join("Application Support")
                            .join("luma")
                            .join("presets"),
                    );
                }
            }
        }
        #[cfg(target_os = "linux")]
        {
            dirs.push(PathBuf::from("/usr/local/share/luma/presets"));
            dirs.push(PathBuf::from("/usr/share/luma/presets"));
        }
        dirs
    }

    /// Return all built-in presets merged with any valid user `.toml` presets found in XDG config dirs.
    pub fn all_presets() -> Vec<Preset> {
        let mut presets = Self::built_in_presets();
        for dir in Self::user_presets_dirs() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            let mut paths: Vec<PathBuf> = entries
                .filter_map(|e| e.ok().map(|de| de.path()))
                .filter(|p| {
                    p.is_file()
                        && p.extension()
                            .and_then(|s| s.to_str())
                            .map(|e| e.eq_ignore_ascii_case("toml"))
                            .unwrap_or(false)
                })
                .collect();
            paths.sort();
            for p in paths {
                if let Ok(custom) = Self::from_toml_file(&p) {
                    if let Some(existing) = presets
                        .iter_mut()
                        .find(|b| b.name.eq_ignore_ascii_case(&custom.name))
                    {
                        *existing = custom;
                    } else {
                        presets.push(custom);
                    }
                }
            }
        }
        presets
    }

    pub fn built_in_presets() -> Vec<Preset> {
        let mut travel = crate::config::Adjustments::default();
        travel.contrast = 8.0;
        travel.vibrance = 12.0;
        travel.highlights = -12.0;
        travel.shadows = 10.0;
        travel.clarity = 6.0;

        let mut portrait = crate::config::Adjustments::default();
        portrait.contrast = -4.0;
        portrait.highlights = -10.0;
        portrait.shadows = 8.0;
        portrait.clarity = -8.0;
        portrait.texture = -4.0;
        portrait.warmth = 4.0;

        let mut monochrome = crate::config::Adjustments::default();
        monochrome.saturation = -100.0;
        monochrome.contrast = 18.0;
        monochrome.clarity = 12.0;
        monochrome.blacks = -8.0;

        let mut documentary = crate::config::Adjustments::default();
        documentary.contrast = 6.0;
        documentary.saturation = -10.0;
        documentary.highlights = -15.0;
        documentary.blacks = -5.0;

        let mut cinema = crate::config::Adjustments::default();
        cinema.contrast = 12.0;
        cinema.highlights = -18.0;
        cinema.shadows = -6.0;
        cinema.warmth = 6.0;
        cinema.vibrance = 8.0;
        cinema.saturation = -6.0;

        vec![
            Preset {
                schema_version: RECIPE_SCHEMA_VERSION,
                name: "natural".to_string(),
                description: "Faithful, restrained photographic rendering preserving scene atmosphere".to_string(),
                mode: RenderingMode::Natural,
                strength: 100.0,
                adjustments: crate::config::Adjustments::default(),
                global_only: false,
                tone_map: None,
            },
            Preset {
                schema_version: RECIPE_SCHEMA_VERSION,
                name: "vivid".to_string(),
                description: "Distinctive modern camera signature with dimensional contrast and rich controlled color".to_string(),
                mode: RenderingMode::Vivid,
                strength: 100.0,
                adjustments: crate::config::Adjustments::default(),
                global_only: false,
                tone_map: None,
            },
            Preset {
                schema_version: RECIPE_SCHEMA_VERSION,
                name: "travel".to_string(),
                description: "Crisp outdoor & travel rendering with balanced sky highlights and open shadows".to_string(),
                mode: RenderingMode::Vivid,
                strength: 75.0,
                adjustments: travel,
                global_only: false,
                tone_map: None,
            },
            Preset {
                schema_version: RECIPE_SCHEMA_VERSION,
                name: "portrait".to_string(),
                description: "Gentle contrast and soft skin-tone rendering with warm natural roll-off".to_string(),
                mode: RenderingMode::Natural,
                strength: 90.0,
                adjustments: portrait,
                global_only: false,
                tone_map: None,
            },
            Preset {
                schema_version: RECIPE_SCHEMA_VERSION,
                name: "monochrome".to_string(),
                description: "Rich tonal black-and-white rendering with deep blacks and microcontrast".to_string(),
                mode: RenderingMode::Natural,
                strength: 100.0,
                adjustments: monochrome,
                global_only: false,
                tone_map: None,
            },
            Preset {
                schema_version: RECIPE_SCHEMA_VERSION,
                name: "documentary".to_string(),
                description: "Muted, timeless editorial color with restrained saturation and crisp tonality".to_string(),
                mode: RenderingMode::Natural,
                strength: 85.0,
                adjustments: documentary,
                global_only: false,
                tone_map: None,
            },
            Preset {
                schema_version: RECIPE_SCHEMA_VERSION,
                name: "cinema".to_string(),
                description: "Filmic highlight roll-off, rich shadows, and subtle warm highlights".to_string(),
                mode: RenderingMode::Vivid,
                strength: 80.0,
                adjustments: cinema,
                global_only: false,
                tone_map: Some(crate::config::ToneMapAlgorithm::Agx),
            },
        ]
    }
}

/// A resolved Recipe containing exact parameters to reproduce an existing rendering deterministically.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recipe {
    pub schema_version: u32,
    pub engine_version: String,
    pub backend: String,
    pub input_file: Option<String>,
    pub camera: Option<String>,
    pub auto_resolved: bool,
    pub config: DevelopmentConfig,
    pub resolved_auto: AutoDecisions,
    pub wb_multipliers: [f32; 3],
}

impl Recipe {
    pub fn new(
        config: DevelopmentConfig,
        resolved_auto: AutoDecisions,
        wb_multipliers: [f32; 3],
        input_file: Option<String>,
        camera: Option<String>,
    ) -> Self {
        let mut cfg = config;
        cfg.use_resolved_auto = true;
        cfg.resolved_auto = Some(resolved_auto.clone());
        cfg.wb_multipliers_override = Some(wb_multipliers);
        Self {
            schema_version: RECIPE_SCHEMA_VERSION,
            engine_version: ENGINE_VERSION.to_string(),
            backend: "cpu".to_string(),
            input_file,
            camera,
            auto_resolved: true,
            config: cfg,
            resolved_auto,
            wb_multipliers,
        }
    }

    pub fn to_toml_string(&self) -> Result<String> {
        toml::to_string_pretty(self)
            .map_err(|e| LumaError::Recipe(format!("Failed to serialize recipe: {e}")))
    }

    pub fn save_toml(&self, path: &Path) -> Result<()> {
        let text = self.to_toml_string()?;
        std::fs::write(path, text)?;
        Ok(())
    }

    pub fn load_toml(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)?;
        let mut recipe: Recipe = toml::from_str(&text).map_err(|e| {
            LumaError::Recipe(format!("Failed to parse recipe {}: {e}", path.display()))
        })?;
        if recipe.schema_version > RECIPE_SCHEMA_VERSION {
            return Err(LumaError::Recipe(format!(
                "Recipe schema version {} is unsupported (max supported: {})",
                recipe.schema_version, RECIPE_SCHEMA_VERSION
            )));
        }
        recipe.config.use_resolved_auto = recipe.auto_resolved;
        recipe.config.resolved_auto = Some(recipe.resolved_auto.clone());
        recipe.config.wb_multipliers_override = Some(recipe.wb_multipliers);
        Ok(recipe)
    }
}

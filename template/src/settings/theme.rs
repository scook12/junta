use std::{borrow::Cow, collections::HashMap, fs, path::Path, rc::Rc};

use anyhow::{Context as _, Result, ensure};
use gpui_kit::{
    App, SharedString, WindowAppearance,
    component::{
        Theme, ThemeConfig, ThemeMode, ThemeRegistry, try_parse_background, try_parse_color,
    },
};
use serde_json::Value;

use super::{Appearance, Settings};

const FONTS: &[(&str, &[u8])] = &[
    (
        "Hack-Regular.ttf",
        include_bytes!("../../assets/fonts/Hack-Regular.ttf"),
    ),
    (
        "FiraCode-Regular.ttf",
        include_bytes!("../../assets/fonts/FiraCode-Regular.ttf"),
    ),
    (
        "Inter-Regular.ttf",
        include_bytes!("../../assets/fonts/Inter-Regular.ttf"),
    ),
    (
        "AtkinsonHyperlegible-Regular.ttf",
        include_bytes!("../../assets/fonts/AtkinsonHyperlegible-Regular.ttf"),
    ),
];

/// Register the four bundled faces in this process before opening the first window.
pub fn register_fonts(cx: &mut App) -> Result<()> {
    for &(file, bytes) in FONTS {
        cx.text_system()
            .add_fonts(vec![Cow::Borrowed(bytes)])
            .with_context(|| format!("Registering embedded font assets/fonts/{file}"))?;
    }
    Ok(())
}

pub(super) struct Candidate {
    pub(super) settings: Settings,
    light: Rc<ThemeConfig>,
    dark: Rc<ThemeConfig>,
}

impl Candidate {
    pub(super) fn parse(path: &Path, text: &str, fonts: &[String], cx: &App) -> Result<Self> {
        let mut settings: Settings = toml::from_str(text)
            .with_context(|| format!("Invalid settings in {}", path.display()))?;
        for (key, name) in [
            ("ui_font", &settings.ui_font),
            ("mono_font", &settings.mono_font),
        ] {
            if name != "system" {
                check_font(name, fonts)
                    .with_context(|| format!("Invalid {key} in {}", path.display()))?;
            }
        }
        settings.theme_path = settings.theme_path.filter(|p| !p.as_os_str().is_empty());
        let variants = match &settings.theme_path {
            None => HashMap::new(),
            Some(relative) => {
                let path = path.parent().unwrap_or(Path::new(".")).join(relative);
                let contents = fs::read_to_string(&path)
                    .with_context(|| format!("Reading theme {}", path.display()))?;
                variants(&contents, fonts)
                    .with_context(|| format!("Invalid theme in {}", path.display()))?
            }
        };
        let registry = ThemeRegistry::global(cx);
        let defaults = Theme::default();
        let resolve = |builtin: &Rc<ThemeConfig>| {
            let mut config = variants.get(&builtin.mode).unwrap_or(builtin).clone();
            let theme = Rc::make_mut(&mut config);
            // Kit retains omitted metrics and highlighting when switching configs. Fill them
            // from Kit's defaults so an edit in one palette cannot leak into the next.
            theme.highlight = theme.highlight.take().or_else(|| builtin.highlight.clone());
            theme.font_size.get_or_insert(defaults.font_size.into());
            theme
                .mono_font_size
                .get_or_insert(defaults.mono_font_size.into());
            theme
                .radius
                .get_or_insert(f32::from(defaults.radius) as usize);
            theme
                .radius_lg
                .get_or_insert(f32::from(defaults.radius_lg) as usize);
            theme
                .window_radius
                .get_or_insert(f32::from(defaults.window_radius) as usize);
            theme.shadow.get_or_insert(defaults.shadow);
            theme.font_family = Some(family(&settings.ui_font, &defaults.font_family));
            theme.mono_font_family = Some(family(&settings.mono_font, &defaults.mono_font_family));
            config
        };
        Ok(Self {
            light: resolve(registry.default_light_theme()),
            dark: resolve(registry.default_dark_theme()),
            settings,
        })
    }

    pub(super) fn apply(self, cx: &mut App) -> Settings {
        let pinned = match self.settings.appearance {
            Appearance::Light => Some(WindowAppearance::Light),
            Appearance::Dark => Some(WindowAppearance::Dark),
            Appearance::System => None,
        };
        cx.set_window_appearance(pinned);
        let mode = pinned.unwrap_or_else(|| cx.window_appearance());
        let theme = Theme::global_mut(cx);
        theme.light_theme = self.light;
        theme.dark_theme = self.dark;
        Theme::change(mode, None, cx);
        self.settings
    }
}

fn family(name: &str, system: &SharedString) -> SharedString {
    if name == "system" {
        system.clone()
    } else {
        name.to_owned().into()
    }
}

fn check_font(name: &str, fonts: &[String]) -> Result<()> {
    ensure!(
        name == ".SystemUIFont" || fonts.iter().any(|family| family == name),
        "font family {name:?} is not installed or bundled"
    );
    Ok(())
}

fn variants(text: &str, fonts: &[String]) -> Result<HashMap<ThemeMode, Rc<ThemeConfig>>> {
    // Kit's one-shot loader keeps the first entry for a name. A fresh registry lets a
    // reload replace an edited palette with the same name, without touching the live one.
    let mut registry = ThemeRegistry::default();
    registry.load_themes_from_str(text)?;
    let document: Value = serde_json::from_str(text)?;
    let entries = document["themes"]
        .as_array()
        .filter(|v| !v.is_empty())
        .context("expected a ThemeSet with a nonempty themes array")?;
    ensure!(
        entries.len() == registry.themes().len(),
        "theme names must be unique"
    );
    let mut variants = HashMap::new();
    for entry in entries {
        let name = entry["name"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .context("each theme needs a name")?;
        let config = registry
            .themes()
            .get(name)
            .context("theme is missing from the Kit registry")?;
        for font in [
            config.font_family.as_ref(),
            config.mono_font_family.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            check_font(font, fonts).with_context(|| format!("Invalid font in {name:?}"))?;
        }
        for size in [config.font_size, config.mono_font_size]
            .into_iter()
            .flatten()
        {
            ensure!(
                size.is_finite() && size > 0.,
                "font sizes in {name:?} must be positive and finite"
            );
        }
        // Kit silently falls back on a bad color. Use its own parsers before applying.
        if let Some(colors) = entry["colors"].as_object() {
            for (key, value) in colors {
                if value.is_null() {
                    continue;
                }
                let color = value
                    .as_str()
                    .with_context(|| format!("Expected a color for {name:?}.{key}"))?;
                let result =
                    if key == "background" || key.ends_with(".background") || key == "overlay" {
                        try_parse_background(color).map(|_| ())
                    } else {
                        try_parse_color(color).map(|_| ())
                    };
                result.with_context(|| format!("Invalid color {color:?} for {name:?}.{key}"))?;
            }
        }
        variants
            .entry(config.mode)
            .or_insert_with(|| config.clone());
    }
    Ok(variants)
}

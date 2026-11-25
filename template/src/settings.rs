use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result, ensure};
use gpui_kit::{App, Global, Window, component::Theme, component::ThemeMode};
use serde::Deserialize;
use tempfile::NamedTempFile;
use toml_edit::{DocumentMut, Item, Value};

mod theme;
pub use theme::register_fonts;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub appearance: Appearance,
    /// Exact family name or "system" for the platform's UI family.
    pub ui_font: String,
    /// Exact family name or "system" for Kit's platform monospace family.
    pub mono_font: String,
    /// Kit ThemeSet JSON, relative to the active TOML file unless absolute.
    pub theme_path: Option<PathBuf>,
    pub user_on_right: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            appearance: Appearance::System,
            ui_font: "system".into(),
            mono_font: "system".into(),
            theme_path: None,
            user_on_right: true,
        }
    }
}

impl Settings {
    /// Call from the window's appearance observer. OS changes never read settings from disk.
    pub fn sync_system_appearance(&self, window: &Window, cx: &mut App) {
        let mode = ThemeMode::from(window.appearance());
        if self.appearance == Appearance::System && Theme::global(cx).mode != mode {
            Theme::change(mode, None, cx);
        }
    }
}

struct LastLoad {
    path: PathBuf,
    settings: Settings,
}

impl Global for LastLoad {}

/// Load and apply settings after Kit initialization and font registration.
/// Pass `true` for `--config`; only a missing implicit default file is optional.
pub fn reload(path: &Path, explicit: bool, cx: &mut App) -> Result<Settings> {
    load(path, explicit, None, cx)
}

/// Apply only the form fields changed since the last load to the current file on disk.
/// Invalid existing input, invalid edits, and write failures leave the live theme alone.
pub fn save_and_reload(
    path: &Path,
    explicit: bool,
    edited: &Settings,
    cx: &mut App,
) -> Result<Settings> {
    load(path, explicit, Some(edited), cx)
}

fn load(path: &Path, explicit: bool, edited: Option<&Settings>, cx: &mut App) -> Result<Settings> {
    let source = match fs::read_to_string(path) {
        Ok(source) => Some(source),
        Err(err) if !explicit && err.kind() == ErrorKind::NotFound && !path.is_symlink() => None,
        Err(err) => {
            return Err(err).with_context(|| format!("Reading settings {}", path.display()));
        }
    };
    let fonts = cx.text_system().all_font_names();
    let mut candidate = theme::Candidate::parse(path, source.as_deref().unwrap_or(""), &fonts, cx)?;
    if let Some(edited) = edited {
        let before = cx
            .try_global::<LastLoad>()
            .filter(|loaded| loaded.path == path)
            .map_or(&candidate.settings, |loaded| &loaded.settings);
        let updated = patch_document(source.as_deref(), before, edited)
            .with_context(|| format!("Editing settings {}", path.display()))?;
        if Some(updated.as_str()) != source.as_deref() {
            candidate = theme::Candidate::parse(path, &updated, &fonts, cx)?;
            replace_file(path, source.as_deref(), &updated)
                .with_context(|| format!("Saving settings {}", path.display()))?;
        }
    }
    let settings = candidate.apply(cx);
    cx.set_global(LastLoad {
        path: path.to_owned(),
        settings: settings.clone(),
    });
    Ok(settings)
}

fn patch_document(source: Option<&str>, before: &Settings, edited: &Settings) -> Result<String> {
    let mut doc: DocumentMut = source.unwrap_or("").parse()?;
    let new = source.is_none();
    let mut set = |key, mut value: Value| {
        if let Some(old) = doc.get_mut(key).and_then(Item::as_value_mut) {
            *value.decor_mut() = old.decor().clone();
            *old = value;
        } else {
            doc[key] = Item::Value(value);
        }
    };
    if new || before.appearance != edited.appearance {
        set("appearance", edited.appearance.as_str().into());
    }
    if new || before.ui_font != edited.ui_font {
        set("ui_font", edited.ui_font.as_str().into());
    }
    if new || before.mono_font != edited.mono_font {
        set("mono_font", edited.mono_font.as_str().into());
    }
    if new || before.user_on_right != edited.user_on_right {
        set("user_on_right", edited.user_on_right.into());
    }
    if before.theme_path != edited.theme_path || (new && edited.theme_path.is_some()) {
        // TOML has no null. A blank path turns off the theme without deleting the key's comments.
        let path = edited.theme_path.as_deref().unwrap_or(Path::new(""));
        set(
            "theme_path",
            path.to_str().context("theme_path is not UTF-8")?.into(),
        );
    }
    Ok(doc.to_string())
}

fn replace_file(path: &Path, original: Option<&str>, updated: &str) -> Result<()> {
    // Replace the target, not the user's dotfiles symlink.
    let destination = if original.is_some() {
        fs::canonicalize(path)?
    } else {
        path.to_owned()
    };
    let parent = destination
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let mut file = NamedTempFile::new_in(parent)?;
    if original.is_some() {
        let permissions = fs::metadata(&destination)?.permissions();
        ensure!(!permissions.readonly(), "settings file is read-only");
        file.as_file().set_permissions(permissions)?;
    }
    file.write_all(updated.as_bytes())?;
    file.as_file().sync_all()?;
    if let Some(original) = original {
        ensure!(
            fs::read_to_string(path)? == original,
            "file changed during the save; reload before trying again"
        );
        file.persist(destination)?;
    } else {
        file.persist_noclobber(destination)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;

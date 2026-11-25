use std::{ffi::OsString, path::PathBuf};

use anyhow::{Context as _, Result, bail, ensure};
use directories::ProjectDirs;

pub(crate) struct Paths {
    pub data: PathBuf,
    pub settings: PathBuf,
    pub explicit_settings: bool,
}

impl Paths {
    pub fn for_app(name: &str, mut args: impl Iterator<Item = OsString>) -> Result<Option<Self>> {
        let mut config = None;
        let mut profile = None;
        while let Some(flag) = args.next() {
            let slot = if flag == "--config" {
                &mut config
            } else if flag == "--data-dir" {
                &mut profile
            } else if flag == "--help" || flag == "-h" {
                println!("Usage: {name} [--config PATH] [--data-dir DIRECTORY]");
                return Ok(None);
            } else {
                bail!("Unknown argument {}. Try --help.", flag.to_string_lossy());
            };
            ensure!(
                slot.is_none(),
                "Duplicate argument {}",
                flag.to_string_lossy()
            );
            let path = args
                .next()
                .with_context(|| format!("Missing path after {}", flag.to_string_lossy()))?;
            ensure!(
                !path.is_empty() && !path.to_string_lossy().starts_with("--"),
                "Expected a path after {}",
                flag.to_string_lossy()
            );
            *slot = Some(PathBuf::from(path));
        }
        let (data, settings_dir) = match profile {
            Some(dir) => (dir.clone(), dir),
            None => {
                let dirs = ProjectDirs::from("", "", name)
                    .context("Cannot find the app's data directory")?;
                (
                    dirs.data_local_dir().to_owned(),
                    dirs.config_dir().to_owned(),
                )
            }
        };
        Ok(Some(Self {
            data,
            explicit_settings: config.is_some(),
            settings: config.unwrap_or_else(|| settings_dir.join("settings.toml")),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_explicit_settings_file_does_not_redirect_saved_work() {
        let args = [
            "--config",
            "themes/desk.toml",
            "--data-dir",
            "profiles/local",
        ]
        .map(OsString::from);
        let paths = Paths::for_app("tiny-desk", args.into_iter())
            .unwrap()
            .unwrap();
        assert_eq!(paths.settings, PathBuf::from("themes/desk.toml"));
        assert_eq!(paths.data, PathBuf::from("profiles/local"));
        assert!(paths.explicit_settings);
    }

    #[test]
    fn two_generated_names_do_not_share_state_or_settings() {
        let first = Paths::for_app("one-workspace", std::iter::empty())
            .unwrap()
            .unwrap();
        let second = Paths::for_app("another-workspace", std::iter::empty())
            .unwrap()
            .unwrap();
        assert_ne!(first.data, second.data);
        assert_ne!(first.settings, second.settings);
    }
}

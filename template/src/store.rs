use std::{
    fs::{self, File, OpenOptions},
    io::{BufWriter, ErrorKind, Write},
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result, ensure};
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use crate::{chat::Transcript, records::Collection, shell::Layout};

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct WorkspaceState {
    version: u32,
    pub layout: Layout,
    pub records: Collection,
    pub chat: Transcript,
}

impl Default for WorkspaceState {
    fn default() -> Self {
        Self::new(
            Layout::default(),
            Collection::default(),
            Transcript::default(),
        )
    }
}

impl WorkspaceState {
    pub fn new(layout: Layout, records: Collection, chat: Transcript) -> Self {
        Self {
            version: 1,
            layout,
            records,
            chat,
        }
    }
}

pub(crate) struct Store {
    path: PathBuf,
    _lock: File,
}

impl Store {
    pub fn open(dir: &Path) -> Result<(Self, WorkspaceState)> {
        fs::create_dir_all(dir).with_context(|| format!("Create {}", dir.display()))?;
        let lock_path = dir.join("workspace.lock");
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&lock_path)
            .with_context(|| format!("Open {}", lock_path.display()))?;
        lock.try_lock().with_context(|| {
            format!(
                "Lock {}. Close any other app using this workspace",
                lock_path.display()
            )
        })?;
        let path = dir.join("state.json");
        let state = match fs::read(&path) {
            Ok(bytes) => {
                let state: WorkspaceState = serde_json::from_slice(&bytes)
                    .with_context(|| format!("Read {}", path.display()))?;
                ensure!(
                    state.version == 1,
                    "Unsupported workspace version {} in {}",
                    state.version,
                    path.display()
                );
                state
            }
            Err(err) if err.kind() == ErrorKind::NotFound && !path.is_symlink() => {
                WorkspaceState::default()
            }
            Err(err) => return Err(err).with_context(|| format!("Read {}", path.display())),
        };
        Ok((Self { path, _lock: lock }, state))
    }

    pub fn save(&self, state: &WorkspaceState) -> Result<()> {
        self.write(state)
            .with_context(|| format!("Save {}", self.path.display()))
    }

    fn write(&self, state: &WorkspaceState) -> Result<()> {
        let dir = self.path.parent().context("Workspace needs a directory")?;
        let mut temp = NamedTempFile::new_in(dir)?;
        {
            let mut out = BufWriter::new(temp.as_file_mut());
            serde_json::to_writer_pretty(&mut out, state)?;
            out.write_all(b"\n")?;
            out.flush()?;
        }
        temp.as_file().sync_all()?;
        temp.persist(&self.path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopen_restores_hidden_panel_width_and_excludes_a_second_writer() {
        let dir = tempfile::tempdir().unwrap();
        let (store, mut state) = Store::open(dir.path()).unwrap();
        state.layout.left.visible = false;
        state.layout.left.width = 307;
        store.save(&state).unwrap();
        assert!(Store::open(dir.path()).is_err());
        drop(store);
        let (_, restored) = Store::open(dir.path()).unwrap();
        assert!(!restored.layout.left.visible);
        assert_eq!(restored.layout.left.width, 307);
    }

    #[test]
    fn invalid_and_newer_workspaces_are_not_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        let mut future = serde_json::to_value(WorkspaceState::default()).unwrap();
        future["version"] = 7.into();
        for bytes in [
            b"broken json".to_vec(),
            serde_json::to_vec(&future).unwrap(),
        ] {
            fs::write(&path, &bytes).unwrap();
            let err = Store::open(dir.path()).err().unwrap();
            assert!(format!("{err:#}").contains("state.json"));
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_dangling_workspace_symlink_is_not_a_new_workspace() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        std::os::unix::fs::symlink(dir.path().join("missing.json"), &path).unwrap();
        let err = Store::open(dir.path()).err().unwrap();
        assert!(format!("{err:#}").contains("state.json"));
        assert!(path.is_symlink());
    }
}

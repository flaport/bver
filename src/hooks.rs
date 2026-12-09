use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use crate::schema::HookConfig;

pub fn validate(hooks: &[HookConfig], root: &Path) -> Result<(), String> {
    for hook in hooks {
        if hook.command.first().is_none_or(|cmd| cmd.is_empty()) {
            return Err("Hook command must contain an executable".into());
        }
        for file in &hook.files {
            if file.as_os_str().is_empty()
                || file
                    .components()
                    .any(|part| !matches!(part, Component::Normal(_)))
            {
                return Err(format!(
                    "Hook output must be a relative project file: {}",
                    file.display()
                ));
            }
            // A declared output may not escape the project through a symlink.
            let mut target = root.to_path_buf();
            for part in file.components() {
                target.push(part);
                if fs::symlink_metadata(&target).is_ok_and(|meta| meta.file_type().is_symlink()) {
                    return Err(format!("Hook output uses a symlink: {}", file.display()));
                }
            }
        }
    }
    Ok(())
}

pub fn run(hooks: &[HookConfig], root: &Path) -> Result<(), String> {
    for hook in hooks {
        println!("Running hook: {:?}", hook.command);
        let status = Command::new(&hook.command[0])
            .args(&hook.command[1..])
            .current_dir(root)
            .status()
            .map_err(|e| format!("Failed to run hook {:?}: {e}", hook.command))?;
        if !status.success() {
            return Err(format!(
                "Hook {:?} failed ({status}); no Git actions performed",
                hook.command
            ));
        }
    }
    Ok(())
}

/// The selected source files and declared hook outputs, including existing edits.
pub struct Snapshot(BTreeMap<PathBuf, Option<Vec<u8>>>);

fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("Failed to read {}: {e}", path.display())),
    }
}

impl Snapshot {
    pub fn capture(paths: impl IntoIterator<Item = PathBuf>) -> Result<Self, String> {
        let mut files = BTreeMap::new();
        for path in paths {
            let content = read_optional(&path)?;
            files.insert(path, content);
        }
        Ok(Self(files))
    }

    pub fn restore(&self) -> Result<(), String> {
        for (path, content) in &self.0 {
            let result = match content {
                Some(bytes) => fs::write(path, bytes),
                None => match fs::remove_file(path) {
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                    result => result,
                },
            };
            result.map_err(|e| format!("Failed to restore {}: {e}", path.display()))?;
        }
        Ok(())
    }

    pub fn changed_files(&self) -> Result<Vec<PathBuf>, String> {
        self.0
            .iter()
            .filter_map(|(path, before)| match read_optional(path) {
                Ok(after) if &after != before => Some(Ok(path.clone())),
                Ok(_) => None,
                Err(e) => Some(Err(e)),
            })
            .collect()
    }

    pub fn diff(&self, root: &Path) -> Result<String, String> {
        let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
        for side in ["before", "after"] {
            fs::create_dir(temp.path().join(side)).map_err(|e| e.to_string())?;
        }
        for (path, before) in &self.0 {
            let relative = path.strip_prefix(root).map_err(|e| e.to_string())?;
            for (side, content) in [("before", before.clone()), ("after", read_optional(path)?)] {
                if let Some(bytes) = content {
                    let target = temp.path().join(side).join(relative);
                    fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
                    fs::write(target, bytes).map_err(|e| e.to_string())?;
                }
            }
        }
        let output = Command::new("git")
            .args([
                "diff",
                "--no-index",
                "--no-ext-diff",
                "--no-color",
                "--no-prefix",
                "--",
                "before",
                "after",
            ])
            .current_dir(temp.path())
            .output()
            .map_err(|e| e.to_string())?;
        if !matches!(output.status.code(), Some(0 | 1)) {
            return Err(format!(
                "Could not generate review diff: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

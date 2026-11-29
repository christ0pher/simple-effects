//! The shell's file side of exports, loads and saves: writing the texts the core rendered
//! ([`crate::model::render_export`]), saving an effect's file (SFX-083) and reading the files it
//! asked for.

use std::path::{Path, PathBuf};

/// Writes each `(path, text)`, making their directories; the paths written, or the first error.
pub fn write_files(files: &[(PathBuf, String)]) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    for (path, text) in files {
        if let Some(dir) = path.parent()
            && !dir.as_os_str().is_empty()
        {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        out.push(path.clone());
    }
    Ok(out)
}

/// The files of the textures folder, relative to it, three levels deep, sorted (SFX-204); a
/// missing folder has none. Which are maps is the core's to say (`model::floor`).
pub fn list_textures(dir: &Path) -> Result<Vec<PathBuf>, String> {
    fn walk(root: &Path, rel: &Path, depth: u32, out: &mut Vec<PathBuf>) -> Result<(), String> {
        let entries = match std::fs::read_dir(root.join(rel)) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && depth == 0 => return Ok(()),
            Err(e) if depth == 0 => return Err(e.to_string()),
            // An unreadable subfolder: the others still count.
            Err(_) => return Ok(()),
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with('.') {
                continue;
            }
            let path = rel.join(&name);
            // Follows links: a linked set folder counts.
            let Ok(meta) = std::fs::metadata(root.join(&path)) else {
                continue;
            };
            if meta.is_dir() && depth < 2 {
                walk(root, &path, depth + 1, out)?;
            } else if meta.is_file() {
                out.push(path);
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(dir, Path::new(""), 0, &mut out)?;
    out.sort();
    Ok(out)
}

/// Reads each file as text.
pub fn read_files(paths: &[PathBuf]) -> Vec<(PathBuf, Result<String, String>)> {
    paths.iter().map(|p| (p.clone(), read(p))).collect()
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| e.to_string())
}

/// Saves an effect's file (SFX-083): with `backup`, the file's previous version copied there
/// first (when it exists); with `create`, refused when the file exists (a save-as never
/// overwrites); the path written, or why not.
pub fn save_file(
    path: &Path,
    text: &str,
    backup: Option<&Path>,
    create: bool,
) -> Result<PathBuf, String> {
    if create && path.exists() {
        return Err(format!("{} exists", path.display()));
    }
    if let Some(backup) = backup
        && path.exists()
    {
        if let Some(dir) = backup.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::copy(path, backup).map_err(|e| format!("backup {}: {e}", backup.display()))?;
    }
    write_files(&[(path.to_path_buf(), text.to_string())]).map(|_| path.to_path_buf())
}

/// Reads one file as text.
pub fn read_file(path: &Path) -> Result<String, String> {
    read(path).map_err(|e| format!("{}: {e}", path.display()))
}

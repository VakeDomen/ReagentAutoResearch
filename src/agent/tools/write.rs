use std::fs;
use std::io::Write;

use super::{diff, patch, path_safety};

pub fn write_file(path: &str, content: &str) -> Result<String, String> {
    path_safety::check_write_path(path)?;
    let original = fs::read_to_string(path).ok();
    let old_content = original.as_deref().unwrap_or("");

    let parent = std::path::Path::new(path).parent();
    if let Some(dir) = parent {
        if !dir.exists() {
            fs::create_dir_all(dir)
                .map_err(|e| format!("Failed to create directory '{}': {}", dir.display(), e))?;
        }
    }

    let pid = std::process::id();
    let temp_path = format!("{}.write_tmp.{}", path, pid);
    let mut temp_file =
        fs::File::create(&temp_path).map_err(|e| format!("Failed to create temp file: {e}"))?;
    temp_file
        .write_all(content.as_bytes())
        .map_err(|e| format!("Failed to write temp file: {e}"))?;
    temp_file
        .sync_all()
        .map_err(|e| format!("Failed to sync temp file: {e}"))?;
    fs::rename(&temp_path, path).map_err(|e| format!("Failed to replace file: {e}"))?;

    let line_count = content.lines().count();
    let diff = diff::unified_diff(path, old_content, content);
    if let Some(old) = original {
        patch::record_undo(path, old);
    }
    Ok(format!(
        "Successfully wrote {} lines to '{}'.\n{}",
        line_count, path, diff
    ))
}

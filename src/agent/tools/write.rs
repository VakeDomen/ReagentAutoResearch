use std::fs;
use std::io::Write;

pub fn write_file(path: &str, content: &str) -> Result<String, String> {
    let parent = std::path::Path::new(path).parent();
    if let Some(dir) = parent {
        if !dir.exists() {
            fs::create_dir_all(dir)
                .map_err(|e| format!("Failed to create directory '{}': {}", dir.display(), e))?;
        }
    }

    let temp_path = format!("{}.write_tmp", path);
    let mut temp_file = fs::File::create(&temp_path)
        .map_err(|e| format!("Failed to create temp file: {e}"))?;
    temp_file
        .write_all(content.as_bytes())
        .map_err(|e| format!("Failed to write temp file: {e}"))?;
    temp_file
        .sync_all()
        .map_err(|e| format!("Failed to sync temp file: {e}"))?;
    fs::rename(&temp_path, path)
        .map_err(|e| format!("Failed to replace file: {e}"))?;

    let line_count = content.lines().count();
    Ok(format!("Successfully wrote {} lines to '{}'.", line_count, path))
}

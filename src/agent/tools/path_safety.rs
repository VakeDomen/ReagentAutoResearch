use std::path::Path;

const PROJECT_ROOT: &str = env!("CARGO_MANIFEST_DIR");

pub fn check_write_path(path: &str) -> Result<(), String> {
    let target = Path::new(path);

    let root_canonical = Path::new(PROJECT_ROOT)
        .canonicalize()
        .map_err(|_| format!("Cannot resolve project root '{}'", PROJECT_ROOT))?;

    let target_canonical = if target.exists() {
        target
            .canonicalize()
            .map_err(|e| format!("Cannot resolve path '{}': {}", path, e))?
    } else {
        let parent = target
            .parent()
            .ok_or_else(|| format!("Cannot determine parent of '{}'", path))?;
        let parent_canonical = parent.canonicalize().map_err(|e| {
            format!(
                "Cannot resolve parent directory of '{}': {}. \
                 The parent directory must exist before creating a file.",
                path, e
            )
        })?;
        let filename = target
            .file_name()
            .ok_or_else(|| format!("Invalid path '{}'", path))?;
        parent_canonical.join(filename)
    };

    if !target_canonical.starts_with(&root_canonical) {
        return Err(format!(
            "Write access denied: '{}' resolves to '{}', which is outside \
             the project directory '{}'. \
             You can only edit files inside the project tree.",
            path,
            target_canonical.display(),
            PROJECT_ROOT,
        ));
    }

    Ok(())
}

pub fn project_root() -> &'static str {
    PROJECT_ROOT
}

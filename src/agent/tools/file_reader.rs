use std::fs;

#[allow(dead_code)]
pub fn read_file(path: &str, max_lines: Option<usize>) -> Result<String, String> {
    let content = fs::read_to_string(path)
        .map_err(|e| format!("Failed to read file '{path}': {e}"))?;

    if let Some(max) = max_lines {
        let lines: Vec<&str> = content.lines().take(max).collect();
        let total = content.lines().count();
        let result = lines.join("\n");
        if total > max {
            Ok(format!(
                "{}\n\n... (showing {} of {} lines)",
                result, max, total
            ))
        } else {
            Ok(result)
        }
    } else {
        Ok(content)
    }
}

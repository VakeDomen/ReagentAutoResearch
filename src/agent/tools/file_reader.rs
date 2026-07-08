use std::fs;

pub fn read_file(
    path: &str,
    offset: Option<usize>,
    limit: Option<usize>,
) -> Result<String, String> {
    let content =
        fs::read_to_string(path).map_err(|e| format!("Failed to read file '{path}': {e}"))?;

    let lines: Vec<&str> = content.lines().collect();
    let total = lines.len();
    let start = offset.unwrap_or(1).saturating_sub(1);
    let limit = limit.unwrap_or(500);
    let end = std::cmp::min(start + limit, total);

    if start >= total {
        return Ok(format!(
            "Offset {} exceeds file length of {} lines.",
            start + 1,
            total
        ));
    }

    let shown: Vec<String> = lines[start..end]
        .iter()
        .enumerate()
        .map(|(i, line)| format!("{}: {}", start + i + 1, line))
        .collect();

    let mut result = shown.join("\n");

    if end < total {
        result.push_str(&format!(
            "\n\n... (showing lines {}-{} of {} lines. Use offset={} to see more.)",
            start + 1,
            end,
            total,
            end + 1,
        ));
    } else if start > 0 || end < total {
        result.push_str(&format!(
            "\n\n... (showing lines {}-{} of {} lines)",
            start + 1,
            end,
            total,
        ));
    }

    Ok(result)
}

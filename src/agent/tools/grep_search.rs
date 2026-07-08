use std::process::Command;

pub fn grep_search(
    pattern: &str,
    path: &str,
    include: Option<&str>,
    context: Option<usize>,
    output_mode: Option<&str>,
) -> Result<String, String> {
    let mut cmd = Command::new("rg");

    let mode = output_mode.unwrap_or("content");

    match mode {
        "files" => {
            cmd.arg("-l");
        }
        "count" => {
            cmd.arg("-c");
        }
        _ => {
            cmd.arg("--line-number").arg("--with-filename");
            if let Some(ctx) = context {
                if ctx > 0 {
                    cmd.arg("-C").arg(ctx.to_string());
                }
            }
        }
    }

    if let Some(ext) = include {
        cmd.arg("--type-add").arg(format!("filter:*.{ext}"));
        cmd.arg("--type").arg("filter");
    }

    cmd.arg("--").arg(pattern).arg(path);

    let output = cmd.output().map_err(|e| format!("Failed to run rg: {e}"))?;

    if output.status.success() {
        let result = String::from_utf8_lossy(&output.stdout).to_string();
        if result.is_empty() {
            Ok("No matches found.".to_string())
        } else {
            Ok(result)
        }
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        if stderr.contains("not found") {
            Err("ripgrep (rg) not found. Install it with: apt install ripgrep or brew install ripgrep".to_string())
        } else if !stderr.is_empty() {
            Err(stderr)
        } else {
            Ok("No matches found.".to_string())
        }
    }
}

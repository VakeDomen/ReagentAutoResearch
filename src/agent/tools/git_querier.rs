use std::process::Command;

#[allow(dead_code)]
pub fn git_log(path: &str, max_count: u32) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(path)
        .arg("log")
        .arg("--oneline")
        .arg("--graph")
        .arg("--decorate")
        .arg(format!("-{max_count}"))
        .output()
        .map_err(|e| format!("Failed to run git log: {e}"))?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        Err(format!("git log failed: {stderr}"))
    }
}

#[allow(dead_code)]
pub fn git_diff(path: &str, args: &[&str]) -> Result<String, String> {
    for arg in args {
        if arg.starts_with("--output") {
            return Err(format!(
                "Rejected unsafe git diff argument: '{arg}'. Use of --output is not allowed."
            ));
        }
    }

    let output = Command::new("git")
        .arg("-C")
        .arg(path)
        .arg("diff")
        .args(args)
        .output()
        .map_err(|e| format!("Failed to run git diff: {e}"))?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        Err(format!("git diff failed: {stderr}"))
    }
}

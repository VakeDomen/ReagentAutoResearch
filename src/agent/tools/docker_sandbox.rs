use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use reagent_rs::{AsyncToolFn, Tool, ToolBuilder, ToolBuilderError, ToolExecutionError};
use serde_json::Value;
use tokio::process::Command;
use tokio::time::timeout;

use super::path_safety;

#[derive(Debug, Clone)]
pub struct DockerSandboxConfig {
    /// Working directory inside the container (mapped to project root).
    pub container_work_dir: PathBuf,

    /// Docker image to use.
    pub image: String,

    /// Timeout per command.
    pub timeout: Duration,

    /// Maximum number of stdout chars returned to the model.
    pub max_stdout_chars: usize,

    /// Maximum number of stderr chars returned to the model.
    pub max_stderr_chars: usize,
}

impl Default for DockerSandboxConfig {
    fn default() -> Self {
        Self {
            container_work_dir: PathBuf::from("/workspace"),
            image: "ubuntu:24.04".to_string(),
            timeout: Duration::from_secs(60),
            max_stdout_chars: 12_000,
            max_stderr_chars: 8_000,
        }
    }
}

/// Check if Docker is available on the host system.
pub async fn check_docker_available() -> Result<(), String> {
    let output = Command::new("docker")
        .arg("--version")
        .output()
        .await
        .map_err(|e| format!("Docker not found: {e}. Is Docker installed and in PATH?"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Docker check failed: {stderr}"));
    }
    Ok(())
}

/// Pull the Docker image if not already present.
pub async fn ensure_image(image: &str) -> Result<(), String> {
    // Check if image exists first
    let check = Command::new("docker")
        .args(["image", "inspect", image])
        .output()
        .await;

    match check {
        Ok(output) if output.status.success() => {
            // Image already exists
            return Ok(());
        }
        _ => {
            // Need to pull
            tracing::info!("Pulling Docker image: {image}");
            let pull = Command::new("docker")
                .args(["pull", image])
                .output()
                .await
                .map_err(|e| format!("Failed to run docker pull: {e}"))?;

            if !pull.status.success() {
                let stderr = String::from_utf8_lossy(&pull.stderr);
                return Err(format!("Failed to pull Docker image '{image}': {stderr}"));
            }
            Ok(())
        }
    }
}

/// Build a Docker sandbox tool that executes bash commands inside a Docker container
/// with the project directory volume-mounted.
pub fn build_docker_sandbox_tool(config: DockerSandboxConfig) -> Result<Tool, ToolBuilderError> {
    let config = Arc::new(config);
    let project_root = path_safety::project_root().to_string();

    let executor: AsyncToolFn = Arc::new(move |args: Value| {
        let config = Arc::clone(&config);
        let project_root = project_root.clone();

        Box::pin(async move {
            let command = args
                .get("command")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    ToolExecutionError::ArgumentParsingError(
                        "docker_sandbox requires a non-empty string `command` argument".into(),
                    )
                })?;

            let container_work_dir_str = config.container_work_dir.to_string_lossy().to_string();
            let volume_mount = format!("{}:{}", project_root, container_work_dir_str);

            let docker_args = vec![
                "run",
                "--rm",                          // Remove container after exit
                "-i",                            // Interactive (keep stdin open)
                "-v",                            // Mount volume
                &volume_mount,
                "-w",                            // Working directory
                &container_work_dir_str,
                "--network",                     // Network access
                "bridge",
                &config.image,
                "bash",
                "-lc",
                command,
            ];

            let output = timeout(
                config.timeout,
                Command::new("docker").args(&docker_args).output(),
            )
            .await;

            let output = match output {
                Ok(Ok(output)) => output,
                Ok(Err(err)) => {
                    return Ok(format!("Failed to execute Docker command.\n\nError:\n{err}"));
                }
                Err(_) => {
                    return Ok(format!(
                        "Docker command timed out after {} seconds.",
                        config.timeout.as_secs()
                    ));
                }
            };

            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);

            let stdout = truncate_chars(&stdout, config.max_stdout_chars);
            let stderr = truncate_chars(&stderr, config.max_stderr_chars);

            let exit_code = output
                .status
                .code()
                .map(|code| code.to_string())
                .unwrap_or_else(|| "terminated by signal".to_string());

            Ok(format!(
                "Command:\n{command}\n\nExit code:\n{exit_code}\n\nStdout:\n{stdout}\n\nStderr:\n{stderr}"
            ))
        })
    });

    ToolBuilder::new()
        .function_name("docker_sandbox")
        .function_description(
            "Executes a bash command inside a Docker sandbox container. \
             The current project directory is volume-mounted into the container at /workspace. \
             You have full freedom inside the container — you can install packages, run commands, \
             and access all files in the project directory. \
             The container is ephemeral (removed after each command), so state is not preserved \
             between calls unless you write to the mounted volume.\n\n\
             Use this for:\n\
             - Running untrusted or experimental code\n\
             - Installing and using system packages\n\
             - Compiling and testing code in a clean environment\n\
             - Any operation that needs full system access",
        )
        .add_required_property(
            "command",
            "string",
            "The bash command to execute inside the Docker container. \
             Example: `ls -la /workspace` or `apt-get update && apt-get install -y python3`.",
        )
        .executor(executor)
        .build()
}

fn truncate_chars(input: &str, max_chars: usize) -> String {
    let mut chars = input.chars();
    let truncated: String = chars.by_ref().take(max_chars).collect();

    if chars.next().is_some() {
        format!("{truncated}\n\n[output truncated]")
    } else {
        truncated
    }
}

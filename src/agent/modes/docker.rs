use std::path::PathBuf;

use crate::agent::flows::build_agent_with_final_answer;
use crate::agent::spawn_notification_forwarder;
use crate::agent::tools::docker_sandbox::{self, DockerSandboxConfig};
use crate::agent::tools::path_safety;
use crate::agent::types::AgentMessage;
use crate::config::AppConfig;
use tokio::sync::mpsc;

pub async fn run(
    config: &AppConfig,
    prompt: &str,
    message_tx: mpsc::Sender<AgentMessage>,
) -> Result<String, Box<dyn std::error::Error + Send>> {
    message_tx
        .send(AgentMessage::StepStarted {
            step_number: 1,
            description: "Docker Sandbox - Initializing".to_string(),
        })
        .await
        .ok();

    // Check Docker availability
    message_tx
        .send(AgentMessage::OutputChunk {
            text: "🔍 Checking Docker availability...\n".to_string(),
        })
        .await
        .ok();

    docker_sandbox::check_docker_available().await.map_err(|e| {
        Box::new(std::io::Error::new(std::io::ErrorKind::Other, e)) as Box<dyn std::error::Error + Send>
    })?;

    message_tx
        .send(AgentMessage::OutputChunk {
            text: "✅ Docker is available.\n".to_string(),
        })
        .await
        .ok();

    // Ensure the Docker image is pulled
    let image = "ubuntu:24.04".to_string();
    message_tx
        .send(AgentMessage::OutputChunk {
            text: format!("📦 Ensuring Docker image `{}` is available (pulling if needed)...\n", image),
        })
        .await
        .ok();

    docker_sandbox::ensure_image(&image).await.map_err(|e| {
        Box::new(std::io::Error::new(std::io::ErrorKind::Other, e)) as Box<dyn std::error::Error + Send>
    })?;

    message_tx
        .send(AgentMessage::OutputChunk {
            text: format!("✅ Docker image `{}` is ready.\n", image),
        })
        .await
        .ok();

    let project_root = path_safety::project_root();

    message_tx
        .send(AgentMessage::OutputChunk {
            text: format!(
                "🚀 Launching Docker sandbox with project directory mounted at `/workspace`.\n\
                 ⚠️  The agent has FULL freedom inside the container — it can install packages,\n\
                    modify files in the mounted volume, and run any command.\n\n",
            ),
        })
        .await
        .ok();

    let system_prompt = format!(
        "You are a Sandboxed Agent — you have full freedom to operate inside a Docker container. \
         Your environment:\n\
         - You are running inside an ephemeral Docker container based on `ubuntu:24.04`.\n\
         - The project directory `{project_root}` is mounted at `/workspace` inside the container.\n\
         - You can use the `docker_sandbox` tool to execute ANY bash command inside the container.\n\
         - You have full root access inside the container — you can install packages (`apt`), \
         run servers, compile code, run tests, etc.\n\
         - Changes to files in `/workspace` persist (they are written to the host project directory).\n\
         - Changes outside `/workspace` are lost when the container exits.\n\
         - Each `docker_sandbox` call creates a fresh container, so state is not preserved \
         between calls unless you write to `/workspace`.\n\n\
         Your capabilities:\n\
         - Install any system packages: `apt-get update && apt-get install -y <package>`\n\
         - Run compilers, interpreters, build tools\n\
         - Execute tests, benchmarks, or any code\n\
         - Access the internet (network bridge mode)\n\
         - Read and write any file in the project directory\n\n\
         Use this environment to accomplish the user's task. You have complete freedom — \
         there are no restrictions on what commands you can run inside the container.",
        project_root = project_root,
    );

    let docker_tool = docker_sandbox::build_docker_sandbox_tool(DockerSandboxConfig {
        container_work_dir: PathBuf::from("/workspace"),
        image: image.clone(),
        ..Default::default()
    })
    .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send>)?;

    let mcp_servers = config.crawlberg.mcp_server().map(|s| vec![s]);

    let (mut agent, notification_rx) = build_agent_with_final_answer(
        config,
        "Docker Sandbox Agent",
        &system_prompt,
        vec![docker_tool],
        mcp_servers,
    )
    .await?;

    agent.max_iterations = Some(usize::MAX);

    spawn_notification_forwarder(
        notification_rx,
        message_tx.clone(),
        Some(config.llm.sampling.num_ctx),
    );

    message_tx
        .send(AgentMessage::StepStarted {
            step_number: 1,
            description: "Docker Sandbox - Running".to_string(),
        })
        .await
        .ok();

    let response = agent
        .invoke_flow(prompt)
        .await
        .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send>)?;
    Ok(response.content.unwrap_or_default())
}

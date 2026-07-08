use reagent_rs::tools::prebuilt::bash::build_bash_tool;

use crate::agent::{build_agent, spawn_notification_forwarder};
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
            description: "Codebase Research".to_string(),
        })
        .await
        .ok();

    let system_prompt =
        "You are a codebase analysis expert. Use grep, file reading, and git tools to analyze code. You have access to bash for running commands.";

    let bash_tool = build_bash_tool(Default::default())
        .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send>)?;

    let mcp_servers = config.crawlberg.mcp_server().map(|s| vec![s]);

    let (mut agent, notification_rx) = build_agent(
        config,
        "Codebase Analyst",
        system_prompt,
        Some(vec![bash_tool]),
        mcp_servers,
        true,
    )
    .await?;

    spawn_notification_forwarder(notification_rx, message_tx.clone());

    let response = agent.invoke_flow(prompt).await
        .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send>)?;
    Ok(response.content.unwrap_or_default())
}

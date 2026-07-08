use reagent_rs::tools::prebuilt::bash::build_bash_tool;

use crate::agent::flows::build_agent_with_final_answer;
use crate::agent::spawn_notification_forwarder;
use crate::agent::tools::{file_reader_tool, git_diff_tool, git_log_tool, grep_tool};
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

    let system_prompt = "You are a codebase analysis expert. Use grep, file reading, and git tools to analyze code. \
         You have access to bash for running commands. When you have the complete analysis, call the \
         `final_answer` tool.";

    let bash_tool = build_bash_tool(Default::default())
        .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send>)?;

    let tools = vec![
        bash_tool,
        grep_tool(),
        file_reader_tool(),
        git_log_tool(),
        git_diff_tool(),
    ];

    let mcp_servers = config.crawlberg.mcp_server().map(|s| vec![s]);

    let (mut agent, notification_rx) = build_agent_with_final_answer(
        config,
        "Codebase Analyst",
        system_prompt,
        tools,
        mcp_servers,
    )
    .await?;

    spawn_notification_forwarder(notification_rx, message_tx.clone());

    let response = agent
        .invoke_flow(prompt)
        .await
        .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send>)?;
    Ok(response.content.unwrap_or_default())
}

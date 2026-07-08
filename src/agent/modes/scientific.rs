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
            description: "Scientific Literature Mining - Search Phase".to_string(),
        })
        .await
        .ok();

    let system_prompt =
        "You are a scientific literature analyst. Search arXiv for papers, fetch them via web scraping, analyze each paper, and synthesize findings into a comparative report.";

    let mcp_servers = config.crawlberg.mcp_server().map(|s| vec![s]);

    let (mut agent, notification_rx) = build_agent(
        config,
        "Scientific Literature Analyst",
        system_prompt,
        None,
        mcp_servers,
        true,
    )
    .await?;

    spawn_notification_forwarder(notification_rx, message_tx.clone());

    let response = agent.invoke_flow(prompt).await
        .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send>)?;
    Ok(response.content.unwrap_or_default())
}

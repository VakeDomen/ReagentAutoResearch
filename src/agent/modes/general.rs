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
            description: "General Research".to_string(),
        })
        .await
        .ok();

    let system_prompt =
        "You are a research analyst expert. Perform thorough web research on the given topic. Use the Crawlberg web scraping tool to gather information from the web.";

    let mcp_servers = config.crawlberg.mcp_server().map(|s| vec![s]);

    let (mut agent, notification_rx) = build_agent(
        config,
        "Chief Research Analyst",
        system_prompt,
        None,
        mcp_servers,
        true,
    )
    .await?;

    agent.max_iterations = Some(10);

    spawn_notification_forwarder(notification_rx, message_tx.clone());

    let response = agent.invoke_flow(prompt).await
        .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send>)?;
    Ok(response.content.unwrap_or_default())
}

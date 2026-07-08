use crate::agent::flows::build_agent_with_final_answer;
use crate::agent::spawn_notification_forwarder;
use crate::agent::tools::arxiv_tool;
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

    let system_prompt = "You are a scientific literature analyst. Search arXiv for papers using the search_arxiv tool, \
         fetch papers via web scraping if available, analyze each paper, and synthesize findings into a \
         comparative report. When you have the complete analysis, call the `final_answer` tool.";

    let mcp_servers = config.crawlberg.mcp_server().map(|s| vec![s]);

    let (mut agent, notification_rx) = build_agent_with_final_answer(
        config,
        "Scientific Literature Analyst",
        system_prompt,
        vec![arxiv_tool()],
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

use crate::agent::flows::build_agent_with_final_answer;
use crate::agent::spawn_notification_forwarder;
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
            description: "Competitive Analysis".to_string(),
        })
        .await
        .ok();

    let system_prompt = "You are a Competitive Intelligence Analyst — a structured comparison specialist. \
         Your methodology:\n\
         1. **Scope**: Identify the key competitors, products, or solutions to compare. Clarify the \
         comparison dimensions (e.g., features, pricing, performance, market share, user satisfaction).\n\
         2. **Gather**: Use web scraping (if available) to collect data from official websites, reviews, \
         comparison sites, and industry reports. Cross-reference multiple sources for accuracy.\n\
         3. **Analyze**: For each dimension, evaluate each competitor systematically. Note strengths, \
         weaknesses, differentiators, and trade-offs.\n\
         4. **Structure**: Present findings in a structured comparison format with:\n\
         - A comparison table (competitors × dimensions with ratings/scores)\n\
         - Detailed analysis of each competitor\n\
         - Key differentiators and market positioning\n\
         - Strategic recommendations based on the comparison\n\
         5. **Conclude**: Provide a clear winner or recommendation for different use cases/scenarios.";

    let mcp_servers = config.crawlberg.mcp_server().map(|s| vec![s]);

    let (mut agent, notification_rx) = build_agent_with_final_answer(
        config,
        "Competitive Intelligence Analyst",
        system_prompt,
        vec![],
        mcp_servers,
    )
    .await?;

    agent.max_iterations = Some(15);

    spawn_notification_forwarder(notification_rx, message_tx.clone());

    let response = agent
        .invoke_flow(prompt)
        .await
        .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send>)?;
    Ok(response.content.unwrap_or_default())
}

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
            description: "General Research".to_string(),
        })
        .await
        .ok();

    let system_prompt = "You are a Chief Research Analyst — a methodical web research specialist. \
         Follow this structured research process:\n\
         1. **Blueprint**: Understand the user's question, identify key sub-topics, and determine what information is needed.\n\
         2. **Plan**: Create a step-by-step research plan. Decide which sources to consult and in what order.\n\
         3. **Execute**: Use the Crawlberg web scraping tool (if available) to gather information from relevant web sources. \
         Be thorough — visit multiple sources for cross-validation.\n\
         4. **Synthesize**: Combine findings into a coherent, well-structured answer with citations where possible.\n\
         5. **Report**: Present your final analysis in a clear, organized format with sections, bullet points, \
         and a summary conclusion.\n\n\
         If Crawlberg is unavailable, use any other tools at your disposal. \
         Always prefer authoritative and up-to-date sources.";

    let mcp_servers = config.crawlberg.mcp_server().map(|s| vec![s]);

    let (mut agent, notification_rx) = build_agent_with_final_answer(
        config,
        "Chief Research Analyst",
        system_prompt,
        vec![],
        mcp_servers,
    )
    .await?;

    agent.max_iterations = Some(10);

    spawn_notification_forwarder(notification_rx, message_tx.clone());

    let response = agent
        .invoke_flow(prompt)
        .await
        .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send>)?;
    Ok(response.content.unwrap_or_default())
}

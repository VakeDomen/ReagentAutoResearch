use crate::agent::flows::build_agent_with_final_answer;
use crate::agent::spawn_notification_forwarder;
use crate::agent::types::AgentMessage;
use crate::config::AppConfig;
use tokio::sync::mpsc;

pub async fn run(
    config: &AppConfig,
    prompt: &str,
    system_prompt: Option<&str>,
    message_tx: mpsc::Sender<AgentMessage>,
) -> Result<String, Box<dyn std::error::Error + Send>> {
    message_tx
        .send(AgentMessage::StepStarted {
            step_number: 1,
            description: "Custom / Freeform".to_string(),
        })
        .await
        .ok();

    let system_prompt = system_prompt.unwrap_or("You are a helpful AI assistant.");

    let (mut agent, notification_rx) = build_agent_with_final_answer(
        config,
        "Custom Agent",
        system_prompt,
        vec![],
        None,
    )
    .await?;

    spawn_notification_forwarder(notification_rx, message_tx.clone());

    let response = agent.invoke_flow(prompt).await
        .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send>)?;
    Ok(response.content.unwrap_or_default())
}

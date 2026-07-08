pub mod flows;
pub mod modes;
pub mod tools;
pub mod types;

use reagent_rs::flows::FlowFuture;
use reagent_rs::{Agent, AgentBuilder, McpServerType, Notification, Provider, Tool};
use std::sync::Arc;

use crate::config::AppConfig;
use tokio::sync::mpsc;
use types::{AgentCommand, AgentMessage, ResearchMode};

pub struct AgentRunner {
    pub command_tx: mpsc::Sender<AgentCommand>,
}

impl AgentRunner {
    pub fn new(config: AppConfig) -> Self {
        let (command_tx, command_rx) = mpsc::channel(64);

        let current_task = Arc::new(tokio::sync::Mutex::new(None));

        let task_handle = Arc::clone(&current_task);
        tokio::spawn(async move {
            Self::run_background(config, command_rx, task_handle).await;
        });

        Self { command_tx }
    }

    async fn run_background(
        config: AppConfig,
        mut command_rx: mpsc::Receiver<AgentCommand>,
        current_task: Arc<tokio::sync::Mutex<Option<tokio::task::JoinHandle<()>>>>,
    ) {
        while let Some(cmd) = command_rx.recv().await {
            match cmd {
                AgentCommand::Start {
                    mode,
                    prompt,
                    system_prompt,
                    message_tx,
                } => {
                    {
                        let mut guard = current_task.lock().await;
                        if let Some(handle) = guard.take() {
                            handle.abort();
                        }
                    }

                    let config = config.clone();
                    let current_task_clone = Arc::clone(&current_task);
                    let handle = tokio::spawn(async move {
                        let result = Self::run_mode(
                            &config,
                            mode,
                            &prompt,
                            system_prompt.as_deref(),
                            message_tx.clone(),
                        )
                        .await;
                        match result {
                            Ok(response) => {
                                let _ = message_tx.send(AgentMessage::Completed { response }).await;
                            }
                            Err(e) => {
                                let _ = message_tx
                                    .send(AgentMessage::Error {
                                        message: e.to_string(),
                                    })
                                    .await;
                            }
                        }
                    });

                    {
                        let mut guard = current_task_clone.lock().await;
                        *guard = Some(handle);
                    }
                }
                AgentCommand::Cancel => {
                    let mut guard = current_task.lock().await;
                    if let Some(handle) = guard.take() {
                        handle.abort();
                    }
                }
            }
        }
    }

    async fn run_mode(
        config: &AppConfig,
        mode: ResearchMode,
        prompt: &str,
        system_prompt: Option<&str>,
        message_tx: mpsc::Sender<AgentMessage>,
    ) -> Result<String, Box<dyn std::error::Error + Send>> {
        match mode {
            ResearchMode::General => modes::general::run(config, prompt, message_tx).await,
            ResearchMode::Scientific => modes::scientific::run(config, prompt, message_tx).await,
            ResearchMode::Codebase => modes::codebase::run(config, prompt, message_tx).await,
            ResearchMode::Competitive => modes::competitive::run(config, prompt, message_tx).await,
            ResearchMode::Custom => {
                modes::custom::run(config, prompt, system_prompt, message_tx).await
            }
            ResearchMode::DockerSandbox => {
                modes::docker::run(config, prompt, message_tx).await
            }
        }
    }

    pub async fn send_command(&self, cmd: AgentCommand) {
        let _ = self.command_tx.send(cmd).await;
    }
}

#[allow(dead_code)]
pub async fn build_agent(
    config: &AppConfig,
    name: &str,
    system_prompt: &str,
    tools: Option<Vec<Tool>>,
    mcp_servers: Option<Vec<McpServerType>>,
    stream: bool,
) -> Result<(Agent, mpsc::Receiver<Notification>, Option<String>), Box<dyn std::error::Error + Send>>
{
    build_agent_inner(
        config,
        name,
        system_prompt,
        tools,
        mcp_servers,
        stream,
        None::<fn(&mut Agent, String) -> FlowFuture>,
    )
    .await
}

pub async fn build_agent_with_flow<F>(
    config: &AppConfig,
    name: &str,
    system_prompt: &str,
    tools: Option<Vec<Tool>>,
    mcp_servers: Option<Vec<McpServerType>>,
    stream: bool,
    custom_flow: F,
) -> Result<(Agent, mpsc::Receiver<Notification>, Option<String>), Box<dyn std::error::Error + Send>>
where
    F: for<'a> Fn(&'a mut Agent, String) -> FlowFuture<'a> + Send + Sync + 'static,
{
    build_agent_inner(
        config,
        name,
        system_prompt,
        tools,
        mcp_servers,
        stream,
        Some(custom_flow),
    )
    .await
}

async fn build_agent_inner<F>(
    config: &AppConfig,
    name: &str,
    system_prompt: &str,
    tools: Option<Vec<Tool>>,
    mcp_servers: Option<Vec<McpServerType>>,
    stream: bool,
    custom_flow: Option<F>,
) -> Result<(Agent, mpsc::Receiver<Notification>, Option<String>), Box<dyn std::error::Error + Send>>
where
    F: for<'a> Fn(&'a mut Agent, String) -> FlowFuture<'a> + Send + Sync + 'static,
{
    let provider = if config.llm.provider == "ollama" {
        Provider::Ollama
    } else {
        Provider::OpenAi
    };

    let mut builder = AgentBuilder::default()
        .set_name(name)
        .set_provider(provider.clone())
        .set_base_url(&config.llm.base_url)
        .set_model(&config.llm.model)
        .set_system_prompt(system_prompt)
        .set_temperature(config.llm.sampling.temperature as f32)
        .set_top_p(config.llm.sampling.top_p as f32)
        .set_num_predict(config.llm.sampling.max_tokens as i32)
        .set_num_ctx(config.llm.sampling.num_ctx)
        .set_stream(stream);
    if !config.llm.api_key.is_empty() {
        builder = builder.set_api_key(&config.llm.api_key);
    }
    if let Some(tools) = &tools {
        for tool in tools {
            builder = builder.add_tool(tool.clone());
        }
    }
    if let Some(flow_fn) = custom_flow {
        builder = builder.set_flow(flow_fn);
    }

    if let Some(servers) = &mcp_servers {
        for server in servers {
            builder = builder.add_mcp_server(server.clone());
        }
    }

    let build_result = builder.build_with_notification().await;
    match build_result {
        Ok(result) => Ok((result.0, result.1, None)),
        Err(e) => {
            if mcp_servers.is_some() {
                let warning = format!(
                    "Crawlberg web scraping unavailable: {e}. Proceeding with local tools only."
                );
                tracing::warn!("{warning}");
                let mut fallback_builder = AgentBuilder::default()
                    .set_name(name)
                    .set_provider(provider)
                    .set_base_url(&config.llm.base_url)
                    .set_model(&config.llm.model)
                    .set_system_prompt(system_prompt)
                    .set_temperature(config.llm.sampling.temperature as f32)
                    .set_top_p(config.llm.sampling.top_p as f32)
                    .set_num_predict(config.llm.sampling.max_tokens as i32)
                    .set_num_ctx(config.llm.sampling.num_ctx)
                    .set_stream(stream);
                if !config.llm.api_key.is_empty() {
                    fallback_builder = fallback_builder.set_api_key(&config.llm.api_key);
                }
                if let Some(tools) = &tools {
                    for tool in tools {
                        fallback_builder = fallback_builder.add_tool(tool.clone());
                    }
                }
                let (agent, notification_rx) = fallback_builder
                    .build_with_notification()
                    .await
                    .map_err(|e2| Box::new(e2) as Box<dyn std::error::Error + Send>)?;
                Ok((agent, notification_rx, Some(warning)))
            } else {
                Err(Box::new(e) as Box<dyn std::error::Error + Send>)
            }
        }
    }
}

pub fn spawn_notification_forwarder(
    mut notification_rx: mpsc::Receiver<Notification>,
    message_tx: mpsc::Sender<AgentMessage>,
    num_ctx: Option<u32>,
) {
    tokio::spawn(async move {
        let mut last_tool_name: String = String::new();
        let mut step_counter: usize = 0;
        // Token tracking accumulators
        let mut total_output_tokens: u64 = 0;
        let mut total_prompt_tokens: u64 = 0;
        let mut total_completion_tokens: u64 = 0;
        let max_context = num_ctx.unwrap_or(0);
        let mut current_prompt_estimate: usize = 0;
        let mut completion_tokens_at_prompt_start: u64 = 0;
        // Role breakdown from the last ChatRequest
        let mut last_role_breakdown: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();

        while let Some(notification) = notification_rx.recv().await {
            match notification.content {
                reagent_rs::NotificationContent::Done(_success, _response) => {
                    continue;
                }
                reagent_rs::NotificationContent::Token(token) => {
                    let text = token.value.replace("\r\n", "\n").replace('\r', "\n");
                    total_output_tokens += 1;
                    let msg = AgentMessage::OutputChunk { text };
                    if message_tx.send(msg).await.is_err() {
                        break;
                    }
                    // Also send a lightweight token count update
                    let count_msg = AgentMessage::TokenCounted {
                        total_output_tokens,
                    };
                    if message_tx.send(count_msg).await.is_err() {
                        break;
                    }
                    let context_msg = AgentMessage::ContextInfo {
                        history_tokens: current_prompt_estimate.saturating_add(
                            total_output_tokens.saturating_sub(completion_tokens_at_prompt_start)
                                as usize,
                        ),
                        max_context,
                        role_breakdown: last_role_breakdown.clone(),
                    };
                    if message_tx.send(context_msg).await.is_err() {
                        break;
                    }
                }
                reagent_rs::NotificationContent::ToolCallRequest(tc) => {
                    let name = tc.function.name;
                    last_tool_name = name.clone();
                    let msg = AgentMessage::ToolCalled {
                        tool_name: name,
                        args: tc.function.arguments,
                    };
                    if message_tx.send(msg).await.is_err() {
                        break;
                    }
                }
                reagent_rs::NotificationContent::ToolCallSuccessResult(result) => {
                    let msg = AgentMessage::ToolResult {
                        tool_name: last_tool_name.clone(),
                        result,
                    };
                    if message_tx.send(msg).await.is_err() {
                        break;
                    }
                }
                reagent_rs::NotificationContent::ToolCallErrorResult(err) => {
                    let msg = AgentMessage::ToolResult {
                        tool_name: last_tool_name.clone(),
                        result: format!("Error: {err}"),
                    };
                    if message_tx.send(msg).await.is_err() {
                        break;
                    }
                }
                reagent_rs::NotificationContent::PromptRequest(request) => {
                    step_counter += 1;
                    current_prompt_estimate = estimate_prompt_tokens(&request);
                    completion_tokens_at_prompt_start = total_output_tokens;
                    // Compute role breakdown from the messages
                    last_role_breakdown = estimate_role_breakdown(&request.messages);
                    let msg = AgentMessage::StepStarted {
                        step_number: step_counter,
                        description: "Processing prompt...".to_string(),
                    };
                    if message_tx.send(msg).await.is_err() {
                        break;
                    }
                    let context_msg = AgentMessage::ContextInfo {
                        history_tokens: current_prompt_estimate,
                        max_context,
                        role_breakdown: last_role_breakdown.clone(),
                    };
                    if message_tx.send(context_msg).await.is_err() {
                        break;
                    }
                }
                reagent_rs::NotificationContent::PromptSuccessResult(response) => {
                    // Extract usage info from the response if available
                    let prompt_tokens = response
                        .prompt_eval_count
                        .unwrap_or(current_prompt_estimate as u32);
                    let streamed_completion = total_output_tokens
                        .saturating_sub(completion_tokens_at_prompt_start)
                        .min(u32::MAX as u64) as u32;
                    let completion_tokens = response.eval_count.unwrap_or(streamed_completion);
                    total_prompt_tokens += prompt_tokens as u64;
                    total_completion_tokens += completion_tokens as u64;

                    let msg = AgentMessage::StepCompleted {
                        step_number: step_counter,
                        result_summary: "Prompt processed".to_string(),
                    };
                    if message_tx.send(msg).await.is_err() {
                        break;
                    }

                    let usage_msg = AgentMessage::UsageInfo {
                        prompt_tokens,
                        completion_tokens,
                        total_tokens: total_prompt_tokens + total_completion_tokens,
                        total_prompt_tokens,
                        total_completion_tokens,
                    };
                    if message_tx.send(usage_msg).await.is_err() {
                        break;
                    }

                    let ctx_msg = AgentMessage::ContextInfo {
                        history_tokens: (prompt_tokens as usize)
                            .saturating_add(completion_tokens as usize),
                        max_context,
                        role_breakdown: last_role_breakdown.clone(),
                    };
                    if message_tx.send(ctx_msg).await.is_err() {
                        break;
                    }
                }
                reagent_rs::NotificationContent::PromptErrorResult(err) => {
                    let msg = AgentMessage::Error { message: err };
                    if message_tx.send(msg).await.is_err() {
                        break;
                    }
                }
                reagent_rs::NotificationContent::Custom(val) => {
                    // Forward custom notifications (e.g., compaction info) as output chunks
                    if let Some(text) = val.as_str() {
                        let msg = AgentMessage::OutputChunk { text: text.to_string() };
                        if message_tx.send(msg).await.is_err() {
                            break;
                        }
                    }
                }
                _ => continue,
            };
        }
    });
}

fn estimate_prompt_tokens(request: &reagent_rs::ChatRequest) -> usize {
    let text = serde_json::to_string(&request.messages).unwrap_or_default();
    estimate_tokens_from_text(&text)
}

fn estimate_role_breakdown(messages: &[reagent_rs::Message]) -> std::collections::BTreeMap<String, usize> {
    use std::collections::BTreeMap;
    let mut breakdown = BTreeMap::new();
    for msg in messages {
        let role = serde_json::to_value(&msg.role)
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_else(|| format!("{:?}", msg.role));
        let content = msg.content.as_deref().unwrap_or("");
        let tokens = estimate_tokens_from_text(content);
        *breakdown.entry(role).or_insert(0) += tokens;
    }
    breakdown
}

fn estimate_tokens_from_text(text: &str) -> usize {
    let wordish = text.split_whitespace().count();
    let char_estimate = text.chars().count().div_ceil(4);
    wordish.max(char_estimate).max(1)
}

#[cfg(test)]
mod tests {
    use super::estimate_tokens_from_text;

    #[test]
    fn token_estimate_is_nonzero_for_text() {
        assert!(estimate_tokens_from_text("hello world") > 0);
    }

    #[test]
    fn token_estimate_scales_with_text_size() {
        assert!(estimate_tokens_from_text(&"a ".repeat(100)) > estimate_tokens_from_text("a"));
    }
}

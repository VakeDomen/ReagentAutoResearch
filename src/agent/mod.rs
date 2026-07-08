pub mod modes;
pub mod tools;
pub mod types;

use std::sync::Arc;
use reagent_rs::{Agent, AgentBuilder, McpServerType, Notification, Provider, Tool};

use crate::config::AppConfig;
use types::{AgentCommand, AgentMessage, ResearchMode};
use tokio::sync::mpsc;

pub struct AgentRunner {
    pub command_tx: mpsc::Sender<AgentCommand>,
    current_task: Arc<tokio::sync::Mutex<Option<tokio::task::JoinHandle<()>>>>,
}

impl AgentRunner {
    pub fn new(config: AppConfig) -> Self {
        let (command_tx, command_rx) = mpsc::channel(64);

        let current_task = Arc::new(tokio::sync::Mutex::new(None));

        let task_handle = Arc::clone(&current_task);
        tokio::spawn(async move {
            Self::run_background(config, command_rx, task_handle).await;
        });

        Self {
            command_tx,
            current_task,
        }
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
                                let _ = message_tx
                                    .send(AgentMessage::Completed { response })
                                    .await;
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
            ResearchMode::General => {
                modes::general::run(config, prompt, message_tx).await
            }
            ResearchMode::Scientific => {
                modes::scientific::run(config, prompt, message_tx).await
            }
            ResearchMode::Codebase => {
                modes::codebase::run(config, prompt, message_tx).await
            }
            ResearchMode::Competitive => {
                modes::competitive::run(config, prompt, message_tx).await
            }
            ResearchMode::Custom => {
                modes::custom::run(config, prompt, system_prompt, message_tx).await
            }
        }
    }

    pub async fn send_command(&self, cmd: AgentCommand) {
        let _ = self.command_tx.send(cmd).await;
    }
}

pub async fn build_agent(
    config: &AppConfig,
    name: &str,
    system_prompt: &str,
    tools: Option<Vec<Tool>>,
    mcp_servers: Option<Vec<McpServerType>>,
    stream: bool,
) -> Result<(Agent, mpsc::Receiver<Notification>), Box<dyn std::error::Error + Send>> {
    let provider = if config.llm.provider == "ollama" {
        Provider::Ollama
    } else {
        Provider::OpenAi
    };

    let mut builder = AgentBuilder::default()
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
        builder = builder.set_api_key(&config.llm.api_key);
    }

    if let Some(tools) = tools {
        for tool in tools {
            builder = builder.add_tool(tool);
        }
    }

    if let Some(servers) = mcp_servers {
        for server in servers {
            builder = builder.add_mcp_server(server);
        }
    }

    let (agent, notification_rx) = builder.build_with_notification().await
        .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send>)?;
    Ok((agent, notification_rx))
}

pub fn spawn_notification_forwarder(
    mut notification_rx: mpsc::Receiver<Notification>,
    message_tx: mpsc::Sender<AgentMessage>,
) {
    tokio::spawn(async move {
        while let Some(notification) = notification_rx.recv().await {
            let msg = match notification.content {
                reagent_rs::NotificationContent::Done(success, response) => {
                    if success {
                        if let Some(text) = response {
                            AgentMessage::Completed { response: text }
                        } else {
                            continue;
                        }
                    } else {
                        AgentMessage::Error {
                            message: response.unwrap_or_default(),
                        }
                    }
                }
                reagent_rs::NotificationContent::Token(token) => {
                    AgentMessage::OutputChunk { text: token.value }
                }
                reagent_rs::NotificationContent::ToolCallRequest(tc) => {
                    AgentMessage::ToolCalled {
                        tool_name: tc.function.name,
                        args: tc.function.arguments,
                    }
                }
                reagent_rs::NotificationContent::ToolCallSuccessResult(result) => {
                    AgentMessage::ToolResult {
                        tool_name: String::new(),
                        result,
                    }
                }
                reagent_rs::NotificationContent::ToolCallErrorResult(err) => {
                    AgentMessage::ToolResult {
                        tool_name: String::new(),
                        result: format!("Error: {err}"),
                    }
                }
                reagent_rs::NotificationContent::PromptRequest(_) => {
                    AgentMessage::StepStarted {
                        step_number: 0,
                        description: "Processing prompt...".to_string(),
                    }
                }
                reagent_rs::NotificationContent::PromptSuccessResult(_) => {
                    AgentMessage::StepCompleted {
                        step_number: 0,
                        result_summary: "Prompt processed".to_string(),
                    }
                }
                reagent_rs::NotificationContent::PromptErrorResult(err) => {
                    AgentMessage::Error { message: err }
                }
                _ => continue,
            };
            if message_tx.send(msg).await.is_err() {
                break;
            }
        }
    });
}

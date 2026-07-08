use reagent_rs::tools::prebuilt::bash::{BashToolConfig, build_bash_tool};
use std::path::PathBuf;

use crate::agent::flows::build_agent_with_final_answer;
use crate::agent::spawn_notification_forwarder;
use crate::agent::tools::path_safety;
use crate::agent::tools::{
    file_reader_tool, git_diff_tool, git_log_tool, grep_tool, patch_tool, undo_patch_tool,
    write_file_tool,
};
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

    let project_root = path_safety::project_root();

    let system_prompt = format!(
        "You are a Codebase Analyst — a precise codebase exploration and editing expert. \
         Your workflow:\n\
         1. **Explore**: Use `grep_search` to locate relevant code by patterns, `read_file` to inspect \
         files with line numbers, and `git_log`/`git_diff` to understand change history.\n\
         2. **Analyze**: Understand the code structure, dependencies, and logic before making changes. \
         Use `bash` to run tests, build checks, or verify assumptions.\n\
         3. **Edit**: For surgical changes (<30% of a file), use `patch` with surrounding context lines \
         for uniqueness. For new files or large rewrites, use `write_file`. Use `undo_patch` to revert \
         the last edit to a file if something goes wrong.\n\
         4. **Verify**: After editing, use `bash` to run `cargo check`, `cargo test`, or other \
         verification commands to confirm the change is correct.\n\n\
         You can read any file on the system, but can ONLY edit files inside the project directory \
         (`{}`). \
         The `bash` tool's working directory is also locked to the project root. \
         If asked to edit a file outside the project, explain the constraint. \
         Prefer the least invasive change that achieves the goal. Always verify before declaring done.",
        project_root
    );

    let bash_tool = build_bash_tool(BashToolConfig {
        cwd: PathBuf::from(project_root),
        ..Default::default()
    })
    .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send>)?;

    let tools = vec![
        bash_tool,
        grep_tool(),
        file_reader_tool(),
        patch_tool(),
        write_file_tool(),
        undo_patch_tool(),
        git_log_tool(),
        git_diff_tool(),
    ];

    let mcp_servers = config.crawlberg.mcp_server().map(|s| vec![s]);

    let (mut agent, notification_rx) = build_agent_with_final_answer(
        config,
        "Codebase Analyst",
        &system_prompt,
        tools,
        mcp_servers,
    )
    .await?;

    agent.max_iterations = Some(usize::MAX);

    spawn_notification_forwarder(
        notification_rx,
        message_tx.clone(),
        Some(config.llm.sampling.num_ctx),
    );

    let response = agent
        .invoke_flow(prompt)
        .await
        .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send>)?;
    Ok(response.content.unwrap_or_default())
}

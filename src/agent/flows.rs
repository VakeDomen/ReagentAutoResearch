use std::future::Future;
use std::pin::Pin;

use reagent_rs::{
    Agent, AgentError, InvocationBuilder, Message, NotificationHandler, Tool, ToolExecutionError,
    tools::ToolBuilder,
};

use crate::agent::tools::{clean_message, compaction};

/// The `num_ctx` value to use for compaction threshold checks.
/// This is passed through from the config when building the agent.
/// Defaults to 8192 if not provided.
static mut COMPACTION_NUM_CTX: u32 = 8192;

/// Set the context window size for compaction threshold calculations.
pub fn set_compaction_num_ctx(num_ctx: u32) {
    unsafe {
        COMPACTION_NUM_CTX = num_ctx;
    }
}

pub fn final_answer_tool() -> Tool {
    ToolBuilder::new()
        .function_name("final_answer")
        .function_description(
            "Call this tool when you have completed your research and have the final answer. \
             This will submit your final response and end the research session. \
             DO NOT use this tool unless you are fully done — provide the complete final answer \
             as the 'response' parameter. Do NOT call final_answer multiple times.",
        )
        .add_required_property(
            "response",
            "string",
            "Your complete final answer to the user's research question",
        )
        .executor_fn(|args: serde_json::Value| {
            Box::pin(async move {
                let response = args["response"].as_str().ok_or_else(|| {
                    ToolExecutionError::ExecutionFailed("missing 'response' argument".into())
                })?;
                Ok(response.to_string())
            })
        })
        .build()
        .unwrap()
}

pub fn clean_message_from_context_tool() -> Tool {
    clean_message::clean_message_from_context_tool()
}

pub async fn build_agent_with_final_answer(
    config: &crate::config::AppConfig,
    name: &str,
    system_prompt: &str,
    extra_tools: Vec<Tool>,
    mcp_servers: Option<Vec<reagent_rs::McpServerType>>,
) -> Result<
    (Agent, tokio::sync::mpsc::Receiver<reagent_rs::Notification>),
    Box<dyn std::error::Error + Send>,
> {
    use crate::agent::build_agent_with_flow;

    let mut tools = extra_tools;
    tools.push(final_answer_tool());
    tools.push(clean_message_from_context_tool());
    tools.push(compaction::compaction_tool());

    let system_prompt = format!(
        "{}\n\nIMPORTANT: When you have gathered enough information and are ready to provide the \
         final answer, call the `final_answer` tool with your complete response. Do NOT call \
         `final_answer` until you are fully done.\n\n\
         IMPORTANT: Every tool result ends with a **Message ID**. If a response is not useful, \
         call `clean_message_from_context` with that ID to remove it from context and save space.\n\n\
         IMPORTANT: If the conversation context is getting too large, call `compact_context` \
         to summarize older messages and free up space for continued research.",
        system_prompt
    );

    // Set the context window size for automatic compaction checks
    set_compaction_num_ctx(config.llm.sampling.num_ctx);

    let (agent, notification_rx, _mcp_warning) = build_agent_with_flow(
        config,
        name,
        &system_prompt,
        Some(tools),
        mcp_servers,
        true,
        research_flow,
    )
    .await?;

    Ok((agent, notification_rx))
}

fn research_flow(
    agent: &mut Agent,
    prompt: String,
) -> Pin<Box<dyn Future<Output = Result<Message, AgentError>> + Send + '_>> {
    Box::pin(research_flow_inner(agent, prompt))
}

async fn research_flow_inner(agent: &mut Agent, prompt: String) -> Result<Message, AgentError> {
    agent.history.push(Message::user(prompt));

    let max_iter = agent.max_iterations.unwrap_or(usize::MAX);

    for _iteration in 0..max_iter {
        let response = InvocationBuilder::default().invoke_with(agent).await?;

        let has_tool_calls = response
            .message
            .tool_calls
            .as_ref()
            .is_some_and(|calls| !calls.is_empty());

        if !has_tool_calls {
            let content = response.message.content.clone().unwrap_or_default();
            agent.notify_done(true, Some(content.clone())).await;
            return Ok(response.message);
        }

        let tool_calls = response.message.tool_calls.as_ref().unwrap();

        // Check for compact_context call first (before clean_message)
        let compact_call = tool_calls
            .iter()
            .find(|tc| tc.function.name == "compact_context");

        if let Some(call) = compact_call {
            agent.notify_tool_request(call.clone()).await;

            let before_count = agent.history.len();
            let compacted = compaction::compact_history(&mut agent.history);
            let after_count = agent.history.len();

            if compacted {
                agent
                    .notify_tool_success(format!(
                        "Context compaction performed: reduced from {} messages to {} messages. \
                         Older messages have been summarized. The most recent {} messages are preserved.",
                        before_count, after_count, compaction::MIN_KEEP_RECENT
                    ))
                    .await;
            } else {
                agent
                    .notify_tool_success(
                        "Compaction was not needed — the conversation history is still small enough."
                            .to_string(),
                    )
                    .await;
            }

            // If the assistant message that made this call has no text content
            // (only tool_calls), remove it from history to avoid clutter
            if response.message.content.is_none() || response.message.content.as_deref() == Some("") {
                agent.history.retain(|m| m.id != response.message.id);
            }
            continue;
        }

        // Check for clean_message_from_context call
        let clean_call = tool_calls
            .iter()
            .find(|tc| tc.function.name == "clean_message_from_context");

        if let Some(call) = clean_call {
            let message_id = call.function.arguments["message_id"]
                .as_str()
                .unwrap_or("");

            let truncated = if !message_id.is_empty() {
                clean_message::truncate_message_by_id(&mut agent.history, message_id)
            } else {
                false
            };

            if truncated {
                agent
                    .notify_tool_request(call.clone())
                    .await;
                agent
                    .notify_tool_success(format!(
                        "Message `{}` has been truncated to save context space.",
                        message_id
                    ))
                    .await;
            } else {
                agent
                    .notify_tool_request(call.clone())
                    .await;
                agent
                    .notify_tool_error(format!(
                        "No message found with ID `{}`. It may have already been removed or the ID is incorrect.",
                        message_id
                    ))
                    .await;
            }

            // If the assistant message that made this call has no text content
            // (only tool_calls), remove it from history to avoid clutter
            if response.message.content.is_none() || response.message.content.as_deref() == Some("") {
                agent.history.retain(|m| m.id != response.message.id);
            }
            continue;
        }

        // Check for final_answer call
        let final_answer_call = tool_calls
            .iter()
            .find(|tc| tc.function.name == "final_answer");

        if let Some(call) = final_answer_call {
            let result = agent
                .tools
                .as_ref()
                .and_then(|tools| tools.iter().find(|t| t.function.name == "final_answer"))
                .and_then(|tool| Some(tool.execute(call.function.arguments.clone())));

            match result {
                Some(future) => match future.await {
                    Ok(answer) => {
                        agent.notify_tool_request(call.clone()).await;
                        agent.notify_tool_success(answer.clone()).await;
                        agent.history.push(Message::user(format!(
                                "The final_answer tool was called. The research is complete. Final answer:\n\n{}",
                                answer
                            )));
                        let msg = Message::assistant(answer.clone());
                        agent.notify_done(true, Some(answer)).await;
                        return Ok(msg);
                    }
                    Err(e) => {
                        agent
                            .notify_tool_error(format!("final_answer failed: {e}"))
                            .await;
                        agent.history.push(Message::tool(
                            format!("final_answer execution failed: {e}"),
                            "final_answer".to_string(),
                        ));
                    }
                },
                None => {
                    agent
                        .notify_tool_error("final_answer tool not found in agent's tools".into())
                        .await;
                    agent.history.push(Message::tool(
                        "Error: final_answer tool not registered".to_string(),
                        "final_answer".to_string(),
                    ));
                }
            }
        } else {
            // Execute all non-special tool calls
            let mut tool_messages = reagent_rs::call_tools(agent, tool_calls).await;
            // Post-process each tool result to append message ID footer
            for msg in tool_messages.iter_mut() {
                clean_message::append_message_id_footer(msg);
            }
            for msg in tool_messages {
                agent.history.push(msg);
            }

            // Automatic compaction check: if history is too large, compact it
            let num_ctx = unsafe { COMPACTION_NUM_CTX };
            if compaction::should_compact(&agent.history, num_ctx) {
                let before_count = agent.history.len();
                if compaction::compact_history(&mut agent.history) {
                    let after_count = agent.history.len();
                    agent
                        .notify_custom(serde_json::json!(format!(
                            "[Automatic context compaction performed: reduced from {} to {} messages. \
                             Older messages summarized to free up context space.]",
                            before_count, after_count
                        )))
                        .await;
                }
            }
        }
    }

    let fallback = Message::assistant(
        "The research session ended unexpectedly. \
         Please review the partial results above.",
    );
    agent.notify_done(true, fallback.content.clone()).await;
    Ok(fallback)
}

use std::future::Future;
use std::pin::Pin;

use reagent_rs::{Agent, AgentError, InvocationBuilder, Message, NotificationHandler};
use serde::{Deserialize, Serialize};

use crate::agent::flows::final_answer_tool;
use crate::agent::spawn_notification_forwarder;
use crate::agent::tools::clean_message;
use crate::agent::tools::fetch_url_tool;
use crate::agent::tools::path_safety;
use crate::agent::types::AgentMessage;
use crate::config::AppConfig;
use tokio::sync::mpsc;

/// Structured output for competitive analysis comparisons.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComparisonTable {
    /// The competitors, products, or solutions being compared.
    pub competitors: Vec<String>,
    /// The dimensions along which comparison is made (e.g., "Pricing", "Features", "Performance").
    pub dimensions: Vec<String>,
    /// Ratings matrix: ratings[competitor_index][dimension_index] with a score/label.
    pub ratings: Vec<Vec<Rating>>,
    /// Overall summary and strategic recommendations.
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rating {
    /// Numeric score (e.g., 1-10) or qualitative label.
    pub score: String,
    /// Optional brief justification for this rating.
    pub notes: Option<String>,
}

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

    let project_root = path_safety::project_root();
    let project_note = format!(
        "You are operating from the project directory `{}`. Use this context for any file references.\n",
        project_root
    );

    let system_prompt = format!(
        "{}You are a Competitive Intelligence Analyst — a structured comparison specialist. \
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
         5. **Conclude**: Provide a clear winner or recommendation for different use cases/scenarios.\n\n\
         You MUST output your final answer as a JSON object matching the ComparisonTable schema: \
         {{\"competitors\": [...], \"dimensions\": [...], \"ratings\": [[{{\"score\": \"...\", \"notes\": \"...\"}}]], \"summary\": \"...\"}}. \
         Call the final_answer tool with this JSON as the response.",
        project_note
    );

    let mcp_servers = config.crawlberg.mcp_server().map(|s| vec![s]);

    let tools = vec![
        final_answer_tool(),
        clean_message::clean_message_from_context_tool(),
        fetch_url_tool(),
    ];

    let system_prompt = format!(
        "{}\n\nIMPORTANT: When you have gathered enough information and are ready to provide the \
         final answer, call the `final_answer` tool with your complete ComparisonTable JSON response. \
         Do NOT call `final_answer` until you are fully done.\n\n\
         IMPORTANT: Every tool result includes a **Message ID** at the end. If a tool's response \
         is not useful, call `clean_message_from_context` with that message_id to truncate it \
         and save context space.",
        system_prompt
    );

    let (mut agent, notification_rx, _mcp_warning) = crate::agent::build_agent_with_flow(
        config,
        "Competitive Intelligence Analyst",
        &system_prompt,
        Some(tools),
        mcp_servers,
        true,
        competitive_flow,
    )
    .await?;

    // No max_iterations limit — loops run unbounded until final_answer is called or no tool calls remain.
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

fn competitive_flow(
    agent: &mut Agent,
    prompt: String,
) -> Pin<Box<dyn Future<Output = Result<Message, AgentError>> + Send + '_>> {
    Box::pin(competitive_flow_inner(agent, prompt))
}

async fn competitive_flow_inner(agent: &mut Agent, prompt: String) -> Result<Message, AgentError> {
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

        // Check for clean_message_from_context call first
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
                agent.history.push(Message::tool(
                    format!(
                        "Successfully truncated message `{}`. The content has been replaced \
                         with a notice that the output was not useful.",
                        message_id
                    ),
                    call.id.clone().unwrap_or_else(|| "clean_message".to_string()),
                ));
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
                agent.history.push(Message::tool(
                    format!(
                        "Error: No message found with ID `{}`. Check the ID and try again.",
                        message_id
                    ),
                    call.id.clone().unwrap_or_else(|| "clean_message".to_string()),
                ));
            }
            continue;
        }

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

                        // Try to parse as ComparisonTable for validation
                        let display_answer =
                            if let Ok(table) = serde_json::from_str::<ComparisonTable>(&answer) {
                                format!(
                                    "# Competitive Analysis: Comparison Table\n\n\
                                 **Competitors**: {}\n\
                                 **Dimensions**: {}\n\n\
                                 ## Ratings\n\
                                 {}\n\n\
                                 ## Summary\n\
                                 {}",
                                    table.competitors.join(", "),
                                    table.dimensions.join(", "),
                                    format_ratings_table(&table),
                                    table.summary,
                                )
                            } else {
                                answer.clone()
                            };

                        agent.history.push(Message::user(format!(
                            "The final_answer tool was called. The research is complete. Final answer:\n\n{}",
                            display_answer
                        )));
                        let msg = Message::assistant(display_answer);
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
            let mut tool_messages = reagent_rs::call_tools(agent, tool_calls).await;
            // Post-process each tool result to append message ID footer
            for msg in tool_messages.iter_mut() {
                clean_message::append_message_id_footer(msg);
            }
            for msg in tool_messages {
                agent.history.push(msg);
            }
        }
    }

    let fallback = Message::assistant(
        "The competitive analysis session ended unexpectedly. \
         Please review the partial results above.",
    );
    agent.notify_done(true, fallback.content.clone()).await;
    Ok(fallback)
}

/// Format the ratings matrix as a markdown table for display.
fn format_ratings_table(table: &ComparisonTable) -> String {
    let mut output = String::new();
    // Header row
    output.push_str(&format!("| Competitor | {}", table.dimensions.join(" | ")));
    output.push('\n');
    // Separator
    output.push_str(&format!(
        "| --- | {}",
        table
            .dimensions
            .iter()
            .map(|_| " --- ")
            .collect::<Vec<_>>()
            .join("|")
    ));
    output.push('\n');
    // Data rows
    for (i, competitor) in table.competitors.iter().enumerate() {
        if let Some(row) = table.ratings.get(i) {
            let scores: Vec<String> = row
                .iter()
                .map(|r| {
                    if let Some(notes) = &r.notes {
                        format!("{} ({})", r.score, notes)
                    } else {
                        r.score.clone()
                    }
                })
                .collect();
            output.push_str(&format!("| {} | {}\n", competitor, scores.join(" | ")));
        }
    }
    output
}

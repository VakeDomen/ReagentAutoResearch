use std::pin::Pin;
use std::future::Future;

use reagent_rs::{
    tools::ToolBuilder, Agent, AgentError, InvocationBuilder, Message,
    NotificationHandler, Tool, ToolExecutionError,
};

pub fn final_answer_tool() -> Tool {
    ToolBuilder::new()
        .function_name("final_answer")
        .function_description(
            "Call this tool when you have completed your research and have the final answer. \
             This will submit your final response and end the research session. \
             DO NOT use this tool unless you are fully done — provide the complete final answer as the 'response' parameter.",
        )
        .add_required_property(
            "response",
            "string",
            "Your complete final answer to the user's research question",
        )
        .executor_fn(|args: serde_json::Value| {
            Box::pin(async move {
                let response = args["response"]
                    .as_str()
                    .ok_or_else(|| {
                        ToolExecutionError::ExecutionFailed("missing 'response' argument".into())
                    })?;
                Ok(response.to_string())
            })
        })
        .build()
        .unwrap()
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

    let system_prompt = format!(
        "{}\n\nIMPORTANT: When you have gathered enough information and are ready to provide the \
         final answer, call the `final_answer` tool with your complete response. Do NOT call \
         `final_answer` until you are fully done.",
        system_prompt
    );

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

async fn research_flow_inner(
    agent: &mut Agent,
    prompt: String,
) -> Result<Message, AgentError> {
    agent.history.push(Message::user(prompt));

    for iteration in 0.. {
        if let Some(max_iterations) = agent.max_iterations {
            if iteration > max_iterations {
                break;
            }
        }

        let response = InvocationBuilder::default().invoke_with(agent).await?;

        let has_tool_calls = response
            .message
            .tool_calls
            .as_ref()
            .is_some_and(|calls| !calls.is_empty());

        if !has_tool_calls {
            let content = response.message.content.clone().unwrap_or_default();
            agent
                .notify_done(true, Some(content.clone()))
                .await;
            return Ok(response.message);
        }

        let tool_calls = response.message.tool_calls.as_ref().unwrap();
        let final_answer_call = tool_calls.iter().find(|tc| tc.function.name == "final_answer");

        if let Some(call) = final_answer_call {
            let result = agent.tools.as_ref().and_then(|tools| {
                tools.iter().find(|t| t.function.name == "final_answer")
            }).and_then(|tool| {
                Some(tool.execute(call.function.arguments.clone()))
            });

            match result {
                Some(future) => {
                    match future.await {
                        Ok(answer) => {
                            agent.notify_tool_request(call.clone()).await;
                            agent.notify_tool_success(answer.clone()).await;
                            agent.history.push(Message::user(format!(
                                "The final_answer tool was called. The research is complete. Final answer:\n\n{}",
                                answer
                            )));
                            let msg = Message::assistant(answer.clone());
                            agent
                                .notify_done(true, Some(answer))
                                .await;
                            return Ok(msg);
                        }
                        Err(e) => {
                            agent.notify_tool_error(format!("final_answer failed: {e}")).await;
                            agent.history.push(Message::tool(
                                format!("final_answer execution failed: {e}"),
                                "final_answer".to_string(),
                            ));
                        }
                    }
                }
                None => {
                    agent.notify_tool_error("final_answer tool not found in agent's tools".into()).await;
                    agent.history.push(Message::tool(
                        "Error: final_answer tool not registered".to_string(),
                        "final_answer".to_string(),
                    ));
                }
            }
        } else {
            let tool_messages = reagent_rs::call_tools(agent, tool_calls).await;
            for msg in tool_messages {
                agent.history.push(msg);
            }
        }
    }

    let fallback = Message::assistant(
        "The research session reached the maximum number of iterations. \
         Please review the partial results above."
    );
    agent
        .notify_done(true, fallback.content.clone())
        .await;
    Ok(fallback)
}

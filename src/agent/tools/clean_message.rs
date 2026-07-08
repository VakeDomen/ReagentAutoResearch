/// Tool for cleaning/truncating unhelpful tool responses from the conversation context.
///
/// When the agent determines that a previous tool response was not useful, it can call
/// this tool with the message ID of that response. Instead of removing the message entirely,
/// its content is replaced with a truncation notice to save context space.
use reagent_rs::{Message, Tool, ToolExecutionError, tools::ToolBuilder};

pub fn clean_message_from_context_tool() -> Tool {
    ToolBuilder::new()
        .function_name("clean_message_from_context")
        .function_description(
            "Call this tool when a previous tool response was not useful and you want to \
             reclaim context space. Provide the `message_id` of the tool response message \
             (included at the end of every tool result). \
             The message content will be replaced with a truncation notice — it is NOT deleted, \
             just shortened to save tokens.",
        )
        .add_required_property(
            "message_id",
            "string",
            "The ID of the message to truncate. This ID is provided at the end of every tool result.",
        )
        .executor_fn(|args: serde_json::Value| {
            Box::pin(async move {
                let message_id = args["message_id"].as_str().ok_or_else(|| {
                    ToolExecutionError::ExecutionFailed("missing 'message_id' argument".into())
                })?;
                Ok(format!(
                    "Acknowledged. The message with ID `{}` will be truncated from context \
                     on the next iteration to save space.",
                    message_id
                ))
            })
        })
        .build()
        .unwrap()
}

/// Post-process tool result messages to append a message ID footer and a call-to-action
/// telling the agent it can clear the message if it's not useful.
pub fn append_message_id_footer(msg: &mut Message) {
    if let Some(content) = &msg.content {
        let footer = format!(
            "\n\n---\n**Message ID**: `{}`\n*If this response is not useful, \
             call `clean_message_from_context` with this message_id to truncate it and save context space.*",
            msg.id
        );
        msg.content = Some(format!("{}{}", content, footer));
    }
}

/// Process the agent's history to find a message with the given ID and truncate its content.
/// Returns true if the message was found and truncated.
pub fn truncate_message_by_id(history: &mut [Message], message_id: &str) -> bool {
    for msg in history.iter_mut() {
        if msg.id == message_id {
            let role = format!("{:?}", msg.role);
            msg.content = Some(format!(
                "[This {} message (ID: {}) was marked as not useful and has been truncated \
                 to save context space. Original content removed.]",
                role, message_id
            ));
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_append_message_id_footer() {
        let mut msg = Message::tool("some result", "tool_call_1");
        let original_id = msg.id.clone();
        append_message_id_footer(&mut msg);
        let content = msg.content.unwrap();
        assert!(content.contains("Message ID"));
        assert!(content.contains(&original_id));
        assert!(content.contains("clean_message_from_context"));
    }

    #[test]
    fn test_truncate_message_by_id() {
        let mut msgs = vec![
            Message::user("hello"),
            Message::tool("useful result", "call_1"),
            Message::tool("useless result", "call_2"),
        ];
        let target_id = msgs[2].id.clone();
        
        assert!(truncate_message_by_id(&mut msgs, &target_id));
        let content = msgs[2].content.as_deref().unwrap();
        assert!(content.contains("truncated"));
        assert!(content.contains("not useful"));
        
        // Non-existent ID returns false
        assert!(!truncate_message_by_id(&mut msgs, "non-existent-id"));
    }
}

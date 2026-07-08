/// Context compaction for agent conversation history.
///
/// When the conversation history grows too large (approaching the model's
/// context window limit), compaction replaces older messages with a condensed
/// summary while preserving recent messages intact. This keeps the agent
/// functional without losing important context.
use reagent_rs::{Message, Tool, tools::ToolBuilder};

/// Threshold fraction of `num_ctx` at which compaction triggers automatically.
/// E.g., 0.75 means compaction fires when history exceeds 75% of the context window.
const COMPACTION_THRESHOLD: f64 = 0.75;

/// Minimum number of messages to keep after compaction (the most recent ones).
pub const MIN_KEEP_RECENT: usize = 6;

/// Minimum number of messages to retain total after compaction.
pub const MIN_TOTAL_AFTER_COMPACTION: usize = 4;

/// Estimate the token count of a message based on its text content.
fn estimate_message_tokens(msg: &Message) -> usize {
    let text = msg.content.as_deref().unwrap_or("");
    let wordish = text.split_whitespace().count();
    let char_estimate = text.chars().count().div_ceil(4);
    // Tool call JSON also counts
    let tool_calls_json = msg
        .tool_calls
        .as_ref()
        .map(|tc| serde_json::to_string(tc).unwrap_or_default())
        .unwrap_or_default();
    let tc_tokens = tool_calls_json.split_whitespace().count();
    (wordish + tc_tokens).max(char_estimate).max(1)
}

/// Estimate total tokens in the conversation history.
pub fn estimate_history_tokens(history: &[Message]) -> usize {
    history.iter().map(estimate_message_tokens).sum()
}

/// Check if compaction should be triggered based on token count vs context window.
pub fn should_compact(history: &[Message], num_ctx: u32) -> bool {
    if num_ctx == 0 || history.len() <= MIN_TOTAL_AFTER_COMPACTION {
        return false;
    }
    let estimated_tokens = estimate_history_tokens(history);
    let threshold_tokens = (num_ctx as f64 * COMPACTION_THRESHOLD) as usize;
    estimated_tokens > threshold_tokens
}

/// Compact the conversation history by summarizing older messages.
///
/// This function:
/// 1. Keeps the system message (first message) intact.
/// 2. Identifies older messages (everything except the last `MIN_KEEP_RECENT`).
/// 3. Replaces the older messages with a single compacted summary message.
///
/// Returns `true` if compaction was performed, `false` if there wasn't enough
/// history to compact.
pub fn compact_history(history: &mut Vec<Message>) -> bool {
    if history.len() <= MIN_TOTAL_AFTER_COMPACTION {
        return false;
    }

    // Keep the system message (index 0) and the last MIN_KEEP_RECENT messages
    let keep_from_end = MIN_KEEP_RECENT.min(history.len().saturating_sub(1));

    // Determine split point: system msg + recent messages stay
    let split_point = history.len().saturating_sub(keep_from_end);

    // If there's nothing to compact (split_point <= 1, meaning only system msg + recent)
    if split_point <= 1 {
        return false;
    }

    // Messages to compact: indices 1..split_point (skip system message at 0)
    let compact_msgs: Vec<&Message> = history.iter().skip(1).take(split_point - 1).collect();

    if compact_msgs.is_empty() {
        return false;
    }

    // Build a summary from the compacted messages
    let summary = build_compaction_summary(&compact_msgs);

    // Remove the compacted messages (indices 1..split_point)
    // We drain from index 1, removing (split_point - 1) items
    history.drain(1..split_point);

    // Insert the summary message at position 1 (right after system)
    history.insert(1, Message::user(summary));

    true
}

/// Build a textual summary of the compacted messages.
fn build_compaction_summary(msgs: &[&Message]) -> String {
    let mut tool_call_count = 0usize;
    let mut user_msg_count = 0usize;
    let mut assistant_msg_count = 0usize;
    let mut tool_result_count = 0usize;
    let mut total_chars = 0usize;

    for msg in msgs {
        total_chars += msg.content.as_deref().unwrap_or("").len();
        match msg.role {
            reagent_rs::Role::User => user_msg_count += 1,
            reagent_rs::Role::Assistant => {
                assistant_msg_count += 1;
                if msg.tool_calls.as_ref().is_some_and(|c| !c.is_empty()) {
                    tool_call_count += msg.tool_calls.as_ref().unwrap().len();
                }
            }
            reagent_rs::Role::Tool => tool_result_count += 1,
            reagent_rs::Role::System | reagent_rs::Role::Developer => {} // shouldn't appear in compacted range
        }
    }

    format!(
        "[Compacted conversation history — previous messages summarized]\n\
         - User messages: {user_msg_count}\n\
         - Assistant responses: {assistant_msg_count}\n\
         - Tool calls made: {tool_call_count}\n\
         - Tool results received: {tool_result_count}\n\
         - Total text characters: {total_chars}\n\n\
         The above summary replaces the earlier conversation turns. \
         The most recent messages are preserved below in full detail. \
         Continue the research based on the preserved recent context."
    )
}

/// Tool for the agent to explicitly request context compaction.
pub fn compaction_tool() -> Tool {
    ToolBuilder::new()
        .function_name("compact_context")
        .function_description(
            "Call this tool when you notice the conversation context is getting too large \
             and you want to compact older messages to save space. \
             This will summarize older parts of the conversation while keeping recent messages intact. \
             Use this proactively to avoid hitting context limits.",
        )
        .executor_fn(|_args: serde_json::Value| {
            Box::pin(async move {
                Ok("Compaction acknowledged. The older messages will be summarized \
                    on the next iteration to free up context space."
                    .to_string())
            })
        })
        .build()
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use reagent_rs::{Message, Role};

    fn make_msg(role: Role, content: &str) -> Message {
        // Use Message constructors which auto-generate UUIDs
        match role {
            Role::User => Message::user(content),
            Role::Assistant => Message::assistant(content),
            Role::System => Message::system(content),
            Role::Developer => Message::developer(content),
            Role::Tool => Message::tool(content, "test_call_id"),
        }
    }

    fn make_tool_result(content: &str, tool_call_id: &str) -> Message {
        Message::tool(content, tool_call_id)
    }

    #[test]
    fn test_estimate_message_tokens_empty() {
        let msg = Message::user("");
        assert!(estimate_message_tokens(&msg) > 0);
    }

    #[test]
    fn test_estimate_message_tokens_basic() {
        let msg = Message::user("hello world");
        let tokens = estimate_message_tokens(&msg);
        assert!(tokens >= 2); // "hello" + "world" = 2 words
    }

    #[test]
    fn test_estimate_history_tokens() {
        let history = vec![
            Message::system("You are a helpful assistant."),
            Message::user("What is Rust?"),
            Message::assistant("Rust is a systems programming language."),
        ];
        let total = estimate_history_tokens(&history);
        assert!(total > 0);
        // System: 5 words, User: 3 words, Assistant: 7 words = ~15 tokens
        assert!(total >= 15);
    }

    #[test]
    fn test_should_compact_below_threshold() {
        let history = vec![
            Message::system("System prompt"),
            Message::user("Hi"),
            Message::assistant("Hello!"),
        ];
        // With a large context window, small history should not trigger compaction
        assert!(!should_compact(&history, 8192));
    }

    #[test]
    fn test_should_compact_above_threshold() {
        let mut history = vec![Message::system("System prompt")];
        // Add many messages with long content to exceed threshold
        for i in 0..50 {
            history.push(Message::user(&format!("This is user message number {} with some extra padding content to make it larger.", i)));
            history.push(Message::assistant(&format!("This is assistant response number {} with additional explanatory text that takes up more tokens in the context window estimation.", i)));
        }
        // With a small context window, this should trigger compaction
        assert!(should_compact(&history, 512));
    }

    #[test]
    fn test_should_compact_zero_ctx() {
        let history = vec![
            Message::system("System"),
            Message::user("Hi"),
        ];
        assert!(!should_compact(&history, 0));
    }

    #[test]
    fn test_compact_history_too_short() {
        let mut history = vec![
            Message::system("System"),
            Message::user("Hi"),
            Message::assistant("Hello"),
        ];
        assert!(!compact_history(&mut history));
        assert_eq!(history.len(), 3); // unchanged
    }

    #[test]
    fn test_compact_history_basic() {
        // System + 10 user/assistant pairs = 21 messages
        let mut history = vec![Message::system("You are a helpful assistant.")];
        for i in 0..10 {
            history.push(Message::user(&format!("User message {}", i)));
            history.push(Message::assistant(&format!("Assistant response {}", i)));
        }
        assert_eq!(history.len(), 21);

        let result = compact_history(&mut history);
        assert!(result);

        // After compaction: system + summary + last MIN_KEEP_RECENT messages
        // MIN_KEEP_RECENT = 6, so we keep system(1) + summary(1) + 6 recent = 8
        let expected_len = 1 + 1 + MIN_KEEP_RECENT;
        assert_eq!(history.len(), expected_len);

        // First message should still be system
        assert_eq!(history[0].role, Role::System);

        // Second message should be the compaction summary (user role)
        assert_eq!(history[1].role, Role::User);
        assert!(history[1].content.as_deref().unwrap().contains("Compacted"));

        // The last messages should be the original recent ones
        assert_eq!(history.last().unwrap().role, Role::Assistant);
    }

    #[test]
    fn test_compact_history_preserves_recent_messages() {
        let mut history = vec![Message::system("System")];
        for i in 0..15 {
            history.push(Message::user(&format!("User msg {}", i)));
            history.push(Message::assistant(&format!("Assistant msg {}", i)));
        }
        // Total: 1 + 30 = 31 messages

        compact_history(&mut history);

        // The last message should be "Assistant msg 14" (the most recent)
        let last = history.last().unwrap();
        assert_eq!(last.role, Role::Assistant);
        assert_eq!(
            last.content.as_deref().unwrap(),
            "Assistant msg 14"
        );

        // The second-to-last should be "User msg 14"
        let second_last = history.iter().rev().nth(1).unwrap();
        assert_eq!(second_last.role, Role::User);
        assert_eq!(second_last.content.as_deref().unwrap(), "User msg 14");
    }

    #[test]
    fn test_compact_history_only_system_and_recent() {
        // Only system + MIN_KEEP_RECENT messages total — nothing to compact
        let mut history = vec![Message::system("System")];
        for i in 0..3 {
            history.push(Message::user(&format!("User {}", i)));
            history.push(Message::assistant(&format!("Assistant {}", i)));
        }
        // Total: 1 + 6 = 7, keep_from_end = min(6, 6) = 6, split_point = 7-6 = 1
        // split_point <= 1, so no compaction
        assert!(!compact_history(&mut history));
        assert_eq!(history.len(), 7);
    }

    #[test]
    fn test_build_compaction_summary() {
        let msg1 = make_msg(Role::User, "What is Rust?");
        let msg2 = make_msg(Role::Assistant, "Rust is a systems language.");
        let msg3 = make_tool_result("Some tool output", "call_1");
        let msgs = vec![&msg1, &msg2, &msg3];
        let summary = build_compaction_summary(&msgs);
        assert!(summary.contains("Compacted"));
        assert!(summary.contains("User messages: 1"));
        assert!(summary.contains("Assistant responses: 1"));
        assert!(summary.contains("Tool results received: 1"));
    }

    #[test]
    fn test_compact_history_with_tool_results() {
        use reagent_rs::ToolType;

        let mut history = vec![Message::system("System")];
        // Simulate a conversation with tool calls
        for i in 0..8 {
            history.push(Message::user(&format!("Query {}", i)));
            // Assistant makes a tool call
            let mut assistant_msg = Message::assistant("");
            assistant_msg.tool_calls = Some(vec![
                reagent_rs::ToolCall {
                    id: Some(format!("call_{}", i)),
                    tool_type: ToolType::Function,
                    function: reagent_rs::ToolCallFunction {
                        name: "search".to_string(),
                        arguments: serde_json::json!({"q": format!("query {}", i)}),
                    },
                },
            ]);
            history.push(assistant_msg);
            history.push(Message::tool(
                format!("Result for query {}", i),
                format!("call_{}", i),
            ));
            history.push(Message::assistant(&format!("Answer for query {}", i)));
        }
        // Total: 1 + 4*8 = 33 messages

        let result = compact_history(&mut history);
        assert!(result);

        // After compaction: system + summary + MIN_KEEP_RECENT most recent
        let expected = 1 + 1 + MIN_KEEP_RECENT;
        assert_eq!(history.len(), expected);

        // Summary should mention tool calls
        let summary = history[1].content.as_deref().unwrap();
        assert!(summary.contains("Tool calls"));
    }

    #[test]
    fn test_compaction_tool_definition() {
        let tool = compaction_tool();
        assert_eq!(tool.function.name, "compact_context");
        assert!(tool.function.description.contains("compact"));
    }
}

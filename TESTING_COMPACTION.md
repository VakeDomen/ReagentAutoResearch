# Testing Compaction

This document describes how to test the context compaction feature described in [COMPACTION.md](./COMPACTION.md).

## What Is Compaction?

Compaction is the automatic reduction of conversation history to stay within the LLM's context window. Instead of keeping every tool output and reasoning step verbatim, compaction replaces old messages with short "residual" summaries — keeping only the *update* each message made to the agent's understanding.

The design is inspired by ResNet residual learning: the context is a stream, and each turn is a residual update. The persistent **state** (goal, current file, last test result) is never discarded. The **unstructured stream** keeps the last 2 turns at full fidelity; everything older is compressed into one-line residuals.

## Testing Strategy

Compaction has three layers that need testing:

1. **Unit tests** — individual compression rules, token estimation, state extraction
2. **Integration tests** — the full `compact()` pipeline with realistic message sequences
3. **End-to-end / manual tests** — running the agent with compaction enabled and observing behavior

---

## 1. Unit Tests

These test individual functions in isolation. They live in `#[cfg(test)] mod tests` blocks alongside the implementation.

### 1.1 Token Estimation

The token estimator is already tested in `src/agent/mod.rs`:

```rust
#[test]
fn token_estimate_is_nonzero_for_text() {
    assert!(estimate_tokens_from_text("hello world") > 0);
}

#[test]
fn token_estimate_scales_with_text_size() {
    assert!(estimate_tokens_from_text(&"a ".repeat(100)) > estimate_tokens_from_text("a"));
}
```

For compaction, we need a more precise estimator (or at least a consistent one):

```rust
#[test]
fn token_estimate_is_roughly_linear() {
    let small = estimate_tokens_from_text("hello world");
    let large = estimate_tokens_from_text(&"hello world ".repeat(50));
    // 50x the text should give roughly 50x the tokens (within 2x)
    assert!(large as f64 / small as f64 > 25.0);
    assert!(large as f64 / small as f64 < 100.0);
}

#[test]
fn token_estimate_empty_string() {
    assert_eq!(estimate_tokens_from_text(""), 1);
}
```

### 1.2 Compression Rules (`compress()`)

The `compress()` method handles each message type. Each rule should have its own test:

```rust
#[test]
fn compress_successful_tool_result() {
    let msg = Message::tool("some long output", "grep_search");
    // Simulate success (exit code 0)
    let result = compactor.compress(&msg);
    assert!(result.contains("[grep_search"));
    assert!(result.contains("→ OK]"));
    // Should NOT contain the original long output
    assert!(!result.contains("some long output"));
}

#[test]
fn compress_failed_tool_result() {
    let msg = Message::tool("error: file not found\nstack trace...", "read_file");
    // Simulate failure
    let result = compactor.compress_failed(&msg);
    assert!(result.contains("FAIL"));
    // Should keep error lines
    assert!(result.contains("file not found"));
    // Should drop non-error lines
    assert!(!result.contains("stack trace"));
}

#[test]
fn compress_read_file_not_current() {
    let msg = Message::tool("fn main() { ... }", "read_file");
    // Mark path as not the current file
    let result = compactor.compress_read_file(&msg, "/old/path.rs");
    assert!(result.contains("[read:"));
    assert!(result.contains("lines]"));
    // Should NOT contain the file content
    assert!(!result.contains("fn main"));
}

#[test]
fn compress_patch_success() {
    let msg = Message::tool("Applied patch successfully", "patch");
    let result = compactor.compress_patch(&msg, "src/main.rs");
    assert_eq!(result, "[patched:src/main.rs]");
}

#[test]
fn compress_reasoning_no_plan_change() {
    let msg = Message::assistant(
        "Let me think about this... I could try approach A or approach B. \
         Actually approach A is better because... (long reasoning)"
    );
    let result = compactor.compress_reasoning(&msg, "Decided to use approach A");
    assert!(result.contains("[reasoning:"));
    assert!(result.contains("Decided to use approach A"));
    // Should NOT contain the full reasoning text
    assert!(!result.contains("approach B"));
}
```

### 1.3 State Extraction

```rust
#[test]
fn extract_current_state() {
    let history = vec![
        Message::user("Fix the bug in src/main.rs"),
        Message::assistant("I'll look at the file first"),
        Message::tool("fn main() { ... }", "read_file"),
        Message::tool("error[E0308]: mismatched types", "bash"),
    ];
    let state = compactor.extract_state(&history);
    assert_eq!(state.goal, "Fix the bug in src/main.rs");
    assert_eq!(state.current_file, "src/main.rs");
    assert!(state.last_result.contains("error[E0308]"));
}
```

### 1.4 Threshold Check

```rust
#[test]
fn compaction_not_needed_below_threshold() {
    let history = short_history(); // 100 tokens
    let config = CompactionConfig {
        threshold_ratio: 0.65,
        context_window: 8192,
        ..Default::default()
    };
    assert!(!compactor.should_compact(&history, &config));
}

#[test]
fn compaction_needed_above_threshold() {
    let history = long_history(); // 6000 tokens
    let config = CompactionConfig {
        threshold_ratio: 0.65,
        context_window: 8192,  // 65% = 5324 tokens
        ..Default::default()
    };
    assert!(compactor.should_compact(&history, &config));
}

#[test]
fn compaction_triggered_by_tool_call_count() {
    let history = history_with_n_tool_calls(4); // > 3
    let config = CompactionConfig {
        tool_call_threshold: 3,
        ..Default::default()
    };
    assert!(compactor.should_compact(&history, &config));
}
```

### 1.5 Consecutive Noise Removal

```rust
#[test]
fn remove_consecutive_ok_results() {
    let msgs = vec![
        summary("[bash → OK]"),
        summary("[bash → OK]"),
        summary("[grep → OK]"),
    ];
    let result = compactor.remove_consecutive_noise(msgs);
    assert_eq!(result.len(), 2);
    // First OK should be removed, second kept
    assert!(!result[0].contains("bash"));
}

#[test]
fn keep_last_of_consecutive_failures() {
    let msgs = vec![
        summary("[bash → FAIL: build error]"),
        summary("[bash → FAIL: build error]"),
        summary("[bash → FAIL: build error]"),
    ];
    let result = compactor.remove_consecutive_noise(msgs);
    assert_eq!(result.len(), 1);
}
```

---

## 2. Integration Tests

These test the full `compact()` pipeline end-to-end with realistic message sequences.

### 2.1 Basic Compaction Flow

```rust
#[test]
fn compact_replaces_old_messages_with_summaries() {
    let compactor = Compactor::new(CompactionConfig::default());
    
    // Build a history with 6 turns
    let mut history = Vec::new();
    history.push(Message::user("Fix the bug"));
    history.push(Message::assistant("Let me read the file"));
    history.push(Message::tool("fn main() { buggy_code() }", "read_file"));
    history.push(Message::assistant("I see the issue"));
    history.push(Message::tool("error: mismatched types", "bash"));
    history.push(Message::assistant("Let me fix it"));
    history.push(Message::tool("patch applied", "patch"));
    history.push(Message::assistant("Now let me verify"));
    history.push(Message::tool("Build successful", "bash"));
    history.push(Message::assistant("Done"));
    
    let compacted = compactor.compact(&history, &State::default());
    
    // Last 2 turns should be full fidelity
    assert_eq!(compacted.last_two().len(), 2);
    assert!(compacted.last_two()[0].contains("Build successful"));
    
    // Older turns should be compressed
    for msg in compacted.older_than_last_two() {
        assert!(msg.len() < 100, "Compressed messages should be short");
    }
    
    // State header should be present
    assert!(compacted[0].contains("State:"));
}
```

### 2.2 No-Op When Under Threshold

```rust
#[test]
fn compact_returns_original_when_under_threshold() {
    let compactor = Compactor::new(CompactionConfig {
        threshold_ratio: 0.90, // compact at 90%
        context_window: 8192,
        ..Default::default()
    });
    
    let history = short_history(); // 1000 tokens
    let result = compactor.compact(&history, &State::default());
    
    // Should be identical (or at least functionally equivalent)
    assert_eq!(result.len(), history.len());
}
```

### 2.3 State Survives Compaction

```rust
#[test]
fn state_is_preserved_across_compaction() {
    let compactor = Compactor::new(CompactionConfig::default());
    let state = State {
        goal: "Fix the bug in src/main.rs".into(),
        current_file: "src/main.rs".into(),
        last_result: "Build failed: mismatched types".into(),
        ..Default::default()
    };
    
    let history = long_history();
    let compacted = compactor.compact(&history, &state);
    
    // State header should contain the goal
    assert!(compacted[0].contains("Fix the bug"));
    // State header should contain the last result
    assert!(compacted[0].contains("Build failed"));
}
```

### 2.4 Token Budget Is Respected

```rust
#[test]
fn compacted_history_stays_under_budget() {
    let compactor = Compactor::new(CompactionConfig {
        threshold_ratio: 0.65,
        context_window: 4096,
        ..Default::default()
    });
    
    let history = oversized_history(); // 10000 tokens
    let compacted = compactor.compact(&history, &State::default());
    
    let token_count = estimate_tokens(&compacted);
    assert!(
        token_count < 4096,
        "Compacted history ({token_count} tokens) exceeds context window"
    );
}
```

---

## 3. End-to-End / Manual Tests

These test compaction in the real agent loop.

### 3.1 Manual Trigger Test

1. Set a very low `num_ctx` in config (e.g., 2048)
2. Set `threshold_ratio` to 0.5 (compact at 50% = 1024 tokens)
3. Run a simple task: "Read src/main.rs and explain what it does"
4. Observe the TUI context bar — after a few tool calls, the token count should drop
5. Verify the agent still completes the task correctly

### 3.2 Compaction During Long Session

1. Set `num_ctx` to 4096
2. Run a multi-step task: "Find all TODO comments in the codebase, count them, then write a summary to a file"
3. This should trigger multiple tool calls (grep, read_file, write)
4. After ~5-6 tool calls, compaction should trigger
5. Verify:
   - The agent doesn't lose track of the goal
   - The agent can still reference earlier findings
   - Token usage stays under the window

### 3.3 Edge Cases

| Scenario | What to check |
|----------|---------------|
| Single turn, no compaction needed | History is unchanged |
| Exactly at threshold | Compaction triggers but produces minimal changes |
| All tool calls succeed | Consecutive OK removal works |
| All tool calls fail | Only last failure kept |
| Very long file read | File content is replaced with `[read:path, N lines]` |
| Patch followed by read of same file | Old read is compressed, patch is kept |
| Agent changes plan mid-session | New plan is reflected in state header |

### 3.4 Regression Tests

```rust
#[test]
fn compaction_does_not_break_final_answer() {
    // The final_answer tool must still work after compaction
    let compactor = Compactor::new(CompactionConfig::default());
    let mut history = build_history_with_final_answer();
    let compacted = compactor.compact(&history, &State::default());
    
    // The final_answer result should be preserved
    assert!(compacted.iter().any(|m| m.contains("final_answer")));
}

#[test]
fn compaction_does_not_remove_clean_message_tool() {
    // The clean_message_from_context tool must still be callable
    let compactor = Compactor::new(CompactionConfig::default());
    let mut history = build_history_with_clean_message();
    let compacted = compactor.compact(&history, &State::default());
    
    // clean_message tool results should be preserved
    assert!(compacted.iter().any(|m| m.contains("clean_message_from_context")));
}
```

---

## 4. Test Fixtures

To avoid repeating setup code, use helper functions:

```rust
fn short_history() -> Vec<Message> {
    vec![
        Message::user("Hello"),
        Message::assistant("Hi there"),
        Message::tool("result", "tool_call_1"),
    ]
}

fn long_history() -> Vec<Message> {
    let mut msgs = Vec::new();
    msgs.push(Message::user("Start a long research session"));
    for i in 0..10 {
        msgs.push(Message::assistant(format!("Step {} reasoning...", i)));
        msgs.push(Message::tool(
            format!("output of tool call {}", i),
            &format!("tool_{}", i),
        ));
    }
    msgs
}

fn oversized_history() -> Vec<Message> {
    let mut msgs = Vec::new();
    msgs.push(Message::user("Start"));
    for i in 0..50 {
        msgs.push(Message::assistant("a".repeat(200)));
        msgs.push(Message::tool("b".repeat(200), &format!("t{}", i)));
    }
    msgs
}

fn summary(text: &str) -> Message {
    Message::tool(text.to_string(), "summary")
}
```

---

## 5. Running the Tests

```bash
# Run all unit tests
cargo test

# Run only compaction tests (once implemented)
cargo test compaction

# Run with output (for debugging)
cargo test compaction -- --nocapture

# Run a specific test
cargo test compact_replaces_old_messages_with_summaries -- --nocapture
```

---

## 6. What Success Looks Like

- **Unit tests pass**: Each compression rule works correctly
- **Integration tests pass**: The full pipeline reduces token count while preserving essential information
- **Agent still works**: End-to-end tests show the agent completes tasks correctly with compaction enabled
- **No regression**: Existing tests (clean_message, token estimation, etc.) still pass
- **Context bar shows drops**: In the TUI, the context usage bar visibly drops after compaction triggers

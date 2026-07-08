# DOX framework

- DOX is highly performant AGENTS.md hierarchy installed here
- Agent must follow DOX instructions across any edits

## Core Contract

- AGENTS.md files are binding work contracts for their subtrees
- Work products, source materials, instructions, records, assets, and durable docs must stay understandable from the nearest applicable AGENTS.md plus every parent AGENTS.md above it

## Read Before Editing

1. Read the root AGENTS.md
2. Identify every file or folder you expect to touch
3. Walk from the repository root to each target path
4. Read every AGENTS.md found along each route
5. If a parent AGENTS.md lists a child AGENTS.md whose scope contains the path, read that child and continue from there
6. Use the nearest AGENTS.md as the local contract and parent docs for repo-wide rules
7. If docs conflict, the closer doc controls local work details, but no child doc may weaken DOX

Do not rely on memory. Re-read the applicable DOX chain in the current session before editing.

## Update After Editing

Every meaningful change requires a DOX pass before the task is done.

Update the closest owning AGENTS.md when a change affects:

- purpose, scope, ownership, or responsibilities
- durable structure, contracts, workflows, or operating rules
- required inputs, outputs, permissions, constraints, side effects, or artifacts
- user preferences about behavior, communication, process, organization, or quality
- AGENTS.md creation, deletion, move, rename, or index contents

Update parent docs when parent-level structure, ownership, workflow, or child index changes. Update child docs when parent changes alter local rules. Remove stale or contradictory text immediately. Small edits that do not change behavior or contracts may leave docs unchanged, but the DOX pass still must happen.

## Hierarchy

- Root AGENTS.md is the DOX rail: project-wide instructions, global preferences, durable workflow rules, and the top-level Child DOX Index
- Child AGENTS.md files own domain-specific instructions and their own Child DOX Index
- Each parent explains what its direct children cover and what stays owned by the parent
- The closer a doc is to the work, the more specific and practical it must be

## Child Doc Shape

- Create a child AGENTS.md when a folder becomes a durable boundary with its own purpose, rules, responsibilities, workflow, materials, or quality standards
- Work Guidance must reflect the current standards of the project or user instructions; if there are no specific standards or instructions yet, leave it empty
- Verification must reflect an existing check; if no verification framework exists yet, leave it empty and update it when one exists

Default section order:
- Purpose
- Ownership
- Local Contracts
- Work Guidance
- Verification
- Child DOX Index

## Style

- Keep docs concise, current, and operational
- Document stable contracts, not diary entries
- Put broad rules in parent docs and concrete details in child docs
- Prefer direct bullets with explicit names
- Do not duplicate rules across many files unless each scope needs a local version
- Delete stale notes instead of explaining history
- Trim obvious statements, repeated rules, misplaced detail, and warnings for risks that no longer exist

## Closeout

1. Re-check changed paths against the DOX chain
2. Update nearest owning docs and any affected parents or children
3. Refresh every affected Child DOX Index
4. Remove stale or contradictory text
5. Run existing verification when relevant
6. Report any docs intentionally left unchanged and why

## User Preferences

When the user requests a durable behavior change, record it here or in the relevant child AGENTS.md

## Child DOX Index

- `src/` — source code for the ReagentAutoResearch application
- `src/config.rs` — LLM provider configuration loading/saving
- `src/tui/` — ratatui terminal UI (app state machine, screens, widgets, event handling)
- `src/agent/` — background agent runner and research mode implementations
- `src/agent/tools/` — local tool implementations (arXiv, grep, file reader, git, patch, write)
- `src/skills/` — reagent-rs skill collections (summarizer, etc.)
- `scripts/` — repo-owned helper executables used by runtime integrations

---

## Project Blueprint: ReagentAutoResearch

### Purpose

An interactive **terminal UI** application that lets users pick an AI research mode at startup, then runs autonomous multi-agent research workflows using the `reagent-rs` framework. All interaction happens within a beautiful ratatui-powered TUI.

### Ownership

This AGENTS.md owns the project-wide blueprint. Child AGENTS.md files in `src/` own their respective modules.

### Tech Stack

| Component | Choice |
|---|---|
| Language | Rust (edition 2024) |
| Agent framework | `reagent-rs` from `VakeDomen/Reagent` (v0.2.11, git dependency) |
| TUI | `ratatui 0.30` + `crossterm 0.29` |
| Async runtime | `tokio` (full features) |
| LLM default | OpenAI-compatible (any endpoint via `Provider::OpenAi`) |
| LLM optional | Ollama (`Provider::Ollama`, local models) |
| Web scraping | Crawlberg MCP via Docker (`McpServerType::Stdio("docker run --rm ghcr.io/xberg-io/crawlberg:1.0.3 mcp")`) |
| Serialization | `serde` + `serde_json` |
| Config format | TOML at `~/.config/reagent-auto-research/config.toml` |
| Error handling | `color-eyre` |

### Cargo.toml Dependencies

```toml
[dependencies]
reagent-rs = { git = "https://github.com/VakeDomen/Reagent" }
ratatui = "0.30"
crossterm = "0.29"
tokio = { version = "1", features = ["full"] }
tokio-stream = "0.1"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
schemars = "0.8"
color-eyre = "0.6"
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
dirs = "6"
toml = "0.8"
```

### Full Directory Structure

```
reagent-auto-research/
├── Cargo.toml
├── .gitignore
├── config.example.toml
├── AGENTS.md
├── scripts/
│   └── crawlberg_mcp_stdio           # Runs Crawlberg MCP while keeping stderr out of the TUI
└── src/
    ├── main.rs                        # Entry: init tracing, load config, run TUI
    ├── config.rs                      # AppConfig, LlmConfig, ProviderConfig serde types
    ├── tui/
    │   ├── mod.rs
    │   ├── app.rs                     # App state machine (Screen enum)
    │   ├── screens/
    │   │   ├── mod.rs
    │   │   ├── mode_select.rs         # List of 5 research modes
    │   │   ├── research_session.rs    # Main research interaction (3-pane layout)
    │   │   └── config_screen.rs       # Edit LLM provider settings
    │   ├── widgets/
    │   │   ├── mod.rs
    │   │   ├── mode_list.rs           # Reusable ModeList widget
    │   │   ├── input_field.rs         # Text InputField (Paragraph + cursor)
    │   │   ├── output_pane.rs         # Scrolling output pane (Paragraph + Scrollbar)
    │   │   ├── status_bar.rs          # Status bar (spinner, tokens, steps)
    │   │   └── markdown.rs           # Simple markdown-to-Span rendering
    │   └── event.rs                   # Key enum, EventLoop helpers
    ├── agent/
    │   ├── mod.rs                     # AgentRunner: background task
    │   ├── types.rs                   # AgentMessage enum, ResearchMode enum
    │   ├── modes/
    │   │   ├── mod.rs                 # ModeConfig trait
    │   │   ├── general.rs             # General Research (plan-and-execute + Crawlberg)
    │   │   ├── scientific.rs          # Scientific Literature Mining (arXiv pipeline)
    │   │   ├── codebase.rs            # Codebase Research (grep, file, git tools)
    │   │   ├── competitive.rs         # Competitive Analysis (structured comparison)
    │   │   └── custom.rs              # Custom / Freeform (simple agent)
    │   └── tools/
    │       ├── mod.rs
    │       ├── arxiv_search.rs        # Tool: searches arXiv API
    │       ├── grep_search.rs         # Tool: searches file contents (context, output_mode)
    │       ├── file_reader.rs         # Tool: reads file contents (offset, limit, line numbers)
    │       ├── patch.rs              # Tool: search-and-replace edit with 4-strategy fuzzy matching + undo stack
    │       ├── path_safety.rs        # Write-path sandbox: prevents editing files outside project root
    │       ├── write.rs              # Tool: full file overwrite (atomic via temp + rename)
    │       ├── git_querier.rs         # Tool: queries git history
    │       └── wrappers.rs           # ToolBuilder wrappers for all tools
    └── skills/
        └── summarizer/
            ├── skill.json
            └── SKILL.md
```

### Research Modes

| # | Mode | Agent Architecture | Key Tools |
|---|---|---|---|
| 1 | **General Research** | Custom Plan-and-Execute (Blueprint → Planner → Executor → Replanner → Report) | Crawlberg MCP |
| 2 | **Scientific Lit. Mining** | 4-phase pipeline: Search → Fetch → Analyze → Synthesize | arXiv API tool, Crawlberg MCP |
| 3 | **Codebase Research** | Default flow agent with local code tools | grep_search, read_file, patch, write_file, undo_patch, git_log/diff, bash |
| 4 | **Competitive Analysis** | Plan-and-Execute + structured output (ComparisonTable) | Crawlberg MCP |
| 5 | **Custom / Freeform** | Default flow (call_tools + reply) | Configurable tools, user-provided system prompt |

### App State Machine

```
 START ──▶ SelectMode ──▶ ConfigScreen ──▶ ResearchSession ──▶ QUIT
                ▲              │                  │
                └──────────────┘                  │
                Ctrl+C to return                  │
                to mode select ◀──────────────────┘
```

### Agent Message Protocol (TUI ↔ Background Task)

```rust
enum AgentMessage {
    OutputChunk { text: String },
    StepStarted { step_number: usize, description: String },
    StepCompleted { step_number: usize, result_summary: String },
    ToolCalled { tool_name: String, args: serde_json::Value },
    ToolResult { tool_name: String, result: String },
    Completed { response: String },
    Error { message: String },
}
```

### Data Flow

```
 TUI Thread (tokio::select! loop)
   ├── render tick (60 FPS)
   ├── crossterm EventStream (keyboard input)
   └── mpsc::Receiver<AgentMessage> (from background task)

 Background Thread (tokio::spawn)
   ├── reads mpsc::Receiver<AgentCommand> (from TUI)
   ├── runs Agent::invoke_flow()
   ├── reads reagent-rs notification channel
   └── sends AgentMessage variants to TUI
```

### TUI Layout

```
┌─────────────────────────────────────────────────────┐
│  TitleBar: mode name │ model name │ [F1] config     │  Height(1)
├────────────────────┬────────────────────────────────┤
│  Left Pane:        │  Right Pane:                   │
│  Prompt history    │  Agent output                  │  Fill(1)
│  (scrollable list) │  (scrolling Paragraph +        │
│                    │   Scrollbar, word-wrapped)      │
│  InputField        │                                 │
│  (type prompt)     │                                 │
├────────────────────┴────────────────────────────────┤
│  StatusBar: tokens │ steps │ progress spinner        │  Height(1)
└─────────────────────────────────────────────────────┘
```

### Config File (`~/.config/reagent-auto-research/config.toml`)

```toml
[llm]
provider = "openai"        # "openai" | "ollama"
base_url = "https://api.openai.com/v1"
api_key = "sk-..."
model = "gpt-4o"

[llm.sampling]
temperature = 0.7
top_p = 0.9
max_tokens = 4096
num_ctx = 8192

[crawlberg]
enabled = true
# command = "docker run --rm ghcr.io/xberg-io/crawlberg:1.0.3 mcp"

[ui]
theme = "default"
```

### Mode Agent Architectures (Detail)

#### General Research
- Agent name: "Chief Research Analyst"
- Flow: Custom Plan-and-Execute (like example 13 but not prebuild)
- MCP: Crawlberg for web scraping
- Sub-agents: Blueprint (strategist), Planner (JSON plan), Executor (has tools), Replanner (adapts), Report (summarizes)
- max_iterations: 10

#### Scientific Literature Mining
- Agent name: "Scientific Literature Analyst"
- Flow: Custom 4-phase pipeline
- Local tool: `search_arxiv(query, max_results)` — calls `http://export.arxiv.org/api/query`, parses XML
- Phases: Search → Fetch (via Crawlberg) → Analyze (summarize each) → Synthesize (comparative report)

#### Codebase Research
- Agent name: "Codebase Analyst"
- Flow: Default (call_tools + reply)
- Local tools: `grep_search` (with context/output_mode), `read_file` (with offset/limit/line numbers), `patch` (search-and-replace with fuzzy matching), `write_file` (full overwrite), `undo_patch` (revert last edit), `git_log`, `git_diff`
- Bash tool via `add_bash()`
- System prompt: Structured 4-step workflow: Explore → Analyze → Edit → Verify, with tool-specific guidance per step

#### Competitive Analysis
- Agent name: "Competitive Intelligence Analyst"
- Flow: Custom competitive flow with structured ComparisonTable output
- MCP: Crawlberg
- Structured output: `ComparisonTable { competitors, dimensions, ratings, summary }` — formal Rust struct with serde JSON validation
- max_iterations: 15

#### Custom / Freeform
- Agent name: "Custom Agent"
- Flow: Default
- Tools: Configurable
- System prompt: User-provided

### Implementation Phases

| Phase | Files | What it delivers |
|---|---|---|
| P1: Scaffold | `Cargo.toml`, `main.rs`, `config.rs` | Working Rust project, config loading |
| P2: TUI Shell | `tui/` (all), `event.rs`, `app.rs` | Mode selection + config screen, keyboard nav |
| P3: Agent Runner | `agent/mod.rs`, `agent/types.rs`, `agent/modes/custom.rs` | Background agent task, channel communication |
| P4: Research Session | `screens/research_session.rs`, `widgets/*` | 3-pane layout, streaming output, text input |
| P5: General Research | `agent/modes/general.rs` | Plan-and-execute + Crawlberg MCP |
| P6: Scientific Lit | `agent/modes/scientific.rs`, `tools/arxiv_search.rs` | arXiv search, multi-agent pipeline |
| P7: Codebase | `agent/modes/codebase.rs`, `tools/grep_search.rs`, `tools/file_reader.rs`, `tools/patch.rs`, `tools/write.rs`, `tools/git_querier.rs` | Code analysis and editing tools |
| P8: Competitive | `agent/modes/competitive.rs` | Structured output comparison table |
| P9: Polish | All files | Error handling, themes, session persistence, keybindings |

### Key Design Decisions

1. **One background task per research session** — spawned on mode selection, dropped on return to menu. Agent state not preserved across sessions (except config).
2. **Notification forwarding** — reagent-rs notification channel read in background task, converted to `AgentMessage`, forwarded via mpsc to TUI thread.
3. **Custom Plan-and-Execute flow** — not `StatefullPrebuild::plan_and_execute()`, because prebuild sub-agent prompts cannot be overridden.
4. **Crawlberg via `docker run`** — `McpServerType::Stdio("docker run --rm ghcr.io/xberg-io/crawlberg:1.0.3 mcp")`. Docker must be installed.
5. **Config file auto-created** — `~/.config/reagent-auto-research/config.toml` created on first run with defaults.
6. **`ratatui::init()`/`restore()`** — not `ratatui::run()`, because we need `#[tokio::main]` for async agent tasks.
7. **Edit tools (patch, write_file, undo_patch)** — codebase mode only. `patch` uses 4-strategy fuzzy matching (exact → trimmed → whitespace-normalized → indentation-relaxed). Atomic writes via temp + rename. In-memory undo stack (100 entries/file). `write_file` for large changes. No two-phase diff preview — fuzzy matching + bash verification covers it.

### Risks & Mitigations

| Risk | Mitigation |
|---|---|
| Crawlberg Docker image unavailable | Graceful fallback: disable Crawlberg, show TUI warning |
| LLM provider unreachable | Catch errors in background task, forward to TUI |
| Agent stuck in loop | `max_iterations` hard cap per mode |
| Large output overwhelms TUI | Cap output buffer at 10000 lines, truncate oldest |
| No API key for OpenAI | Config screen marks field required; Ollama fallback needs no key |
| Agent edits files outside project | `path_safety::check_write_path` rejects paths not under `CARGO_MANIFEST_DIR`; bash tool CWD locked to project root |
| `reagent-rs` API changes | Pin exact git commit in `Cargo.toml` |

# TODO: ReagentAutoResearch vs karpathy/autoresearch — Gap Analysis

This document assesses the gap between **ReagentAutoResearch** (a Rust/TUI framework for multi-agent research workflows) and **karpathy/autoresearch** (a Python-based autonomous LLM pretraining experiment loop). The core idea of autoresearch is: *give an AI agent a small but real LLM training setup and let it experiment autonomously overnight — modifying code, training for 5 minutes, checking results, keeping or discarding, and repeating.*

**ReagentAutoResearch** is a general-purpose research agent platform (web research, literature mining, codebase analysis, competitive analysis). **karpathy/autoresearch** is a narrow, specific application: autonomous hyperparameter/architecture search for a GPT language model with a fixed 5-minute training budget.

Below are all missing features, architectural gaps, and nice-to-haves, organized by priority.

---

## P0 — Core Missing Features (Must-Have)

### 1. No LLM Training Infrastructure

The entire point of karpathy/autoresearch is the **training loop**. ReagentAutoResearch has zero concept of:

- A `train.py` file that the agent edits
- A `prepare.py` that downloads data and trains a tokenizer
- A training script that runs for a fixed time budget (5 min wall clock)
- A validation metric (`val_bpb` — bits per byte)
- A model architecture (GPT with Muon+AdamW optimizer, Flash Attention 3, ResFormer value embeddings, etc.)

**What to do:** Add a new mode (e.g. `Autoresearch` or `LLM Research`) that:
1. Clones/sets up a training repo (or includes one as a subdirectory)
2. Provides the agent with tools to edit `train.py`
3. Runs experiments with a fixed time budget
4. Parses results and logs to a TSV
5. Keeps improvements (git commit) and discards regressions (git reset)

### 2. No Automated Experiment Loop (research.py equivalent)

karpathy/autoresearch has `research.py` — a fully autonomous experiment orchestrator that:

- Generates experiment ideas (hyperparameter search → architectural modifications → evolutionary mutations)
- Applies changes to `train.py` via string manipulation
- Runs `uv run train.py`, captures output, parses `val_bpb`
- Logs to `results.tsv` with commit hash, val_bpb, memory, status, description
- Keeps improvements (advances branch) and discards regressions (git reset --hard)
- Reports a summary at the end

ReagentAutoResearch has a general agent flow (`research_flow` in `flows.rs`) that just calls tools until `final_answer` — there's no domain-specific experiment loop.

**What to do:** Implement an `AutoresearchStrategy` similar to `ResearchStrategy` in `research.py`:

```rust
// Pseudocode for a new AutoresearchStrategy
struct AutoresearchStrategy {
    baseline_config: HashMap<String, Value>,
    explored_configs: HashSet<Vec<(String, Value)>>,
    phase: Phase, // baseline → hyperparameter_search → architectural → evolutionary
    hparam_space: HashMap<String, Vec<Value>>,
    arch_ideas: Vec<ArchitecturalIdea>,
}

impl AutoresearchStrategy {
    fn next_idea(&mut self, train_py_content: &str) -> (String, String) {
        match self.phase {
            Phase::Baseline => {
                self.phase = Phase::HyperparameterSearch;
                ("baseline (first run)", train_py_content.to_string())
            }
            Phase::HyperparameterSearch => {
                // Try systematic hyperparameter variations
                // e.g., set ASPECT_RATIO to 48, 64, 80
                // set DEPTH to 6, 8, 10, 12
                // set MATRIX_LR to 0.02, 0.04, 0.08
                // ...
            }
            Phase::Architectural => {
                // Apply architectural modifications via string replacement
                // e.g., replace ReLU^2 with GELU, add dropout, remove value embeddings
            }
            Phase::Evolutionary => {
                // Random mutations from current best
            }
        }
    }
}
```

### 3. No Experiment Result Parsing and Comparison

karpathy/autoresearch parses the training script output:

```
val_bpb:          0.997900
training_seconds: 300.1
peak_vram_mb:     45060.2
mfu_percent:      39.80
total_tokens_M:   499.6
num_steps:        953
num_params_M:     50.3
depth:            8
```

And compares against the best so far — keeping improvements, discarding regressions.

**What to do:** Add a `results.tsv` logger and experiment comparator:

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExperimentResult {
    commit: String,
    val_bpb: f64,
    memory_gb: f64,
    status: ExperimentStatus, // keep, discard, crash
    description: String,
    training_seconds: f64,
    num_steps: u64,
    num_params_m: f64,
    depth: u32,
    mfu_percent: f64,
    total_tokens_m: f64,
}

struct ResultsTracker {
    results_path: PathBuf,
    best_val_bpb: Option<f64>,
}

impl ResultsTracker {
    fn load(&self) -> Vec<ExperimentResult> { /* parse TSV */ }
    fn append(&mut self, result: &ExperimentResult) { /* write TSV row */ }
    fn is_improvement(&self, val_bpb: f64) -> bool { /* lower is better */ }
}
```

### 4. No Git-Based Experiment Branching

karpathy/autoresearch creates experiment branches (`autoresearch/<date>`) and uses git to:

- Commit each experiment's change to `train.py`
- `git reset --hard HEAD~1` if the experiment is worse
- Advance the branch if the experiment is better

ReagentAutoResearch has `git_log` and `git_diff` tools but no git branching/committing/reset logic for experiments.

**What to do:** Add git operations as part of the experiment loop:

```rust
fn git_commit(message: &str) -> Result<String> {
    // git add train.py
    // git commit -m "experiment #N: description"
    // git rev-parse --short HEAD
}

fn git_reset_hard(target: &str) -> Result<()> {
    // git reset --hard HEAD~1
}

fn git_create_branch(name: &str) -> Result<()> {
    // git checkout -b autoresearch/<date>
}
```

---

## P1 — High Priority Features

### 5. No Fixed Time Budget Training Execution

The autoresearch training always runs for exactly 5 minutes (wall clock, excluding startup). The agent needs to:

1. Run `uv run train.py` with a timeout (e.g., 10 min max)
2. Capture stdout/stderr
3. Detect crashes (NaN loss, Python tracebacks, OOM)
4. Parse the summary block

**What to do:** Add a `run_training` tool that wraps subprocess execution:

```rust
#[derive(serde::Deserialize)]
struct RunTrainingArgs {
    command: String, // "uv run train.py"
    timeout_seconds: u64, // 600
}

async fn run_training(args: RunTrainingArgs) -> Result<String> {
    let output = tokio::process::Command::new("sh")
        .arg("-c")
        .arg(&args.command)
        .timeout(Duration::from_secs(args.timeout_seconds))
        .output()
        .await?;
    // Parse output for val_bpb, peak_vram_mb, etc.
    // Detect crashes (Traceback, FAIL, OOM)
    Ok(parsed_output)
}
```

### 6. No Training Environment Setup

karpathy/autoresearch requires:
- Python 3.10+ with `uv` package manager
- PyTorch 2.9.1 with CUDA
- NVIDIA GPU (H100 tested)
- Data download (`uv run prepare.py`) — downloads ~10 shards of parquet data + trains a BPE tokenizer
- Tokenizer cache at `~/.cache/autoresearch/`

**What to do:** Add a setup/validation step:

```rust
async fn verify_training_environment() -> Result<EnvStatus> {
    // Check if uv is installed
    // Check if CUDA is available
    // Check if data exists at ~/.cache/autoresearch/
    // Check if tokenizer is trained
    // Return status with guidance for the user
}
```

### 7. No Hyperparameter Search Space

karpathy/autoresearch defines a structured search space:

```python
HYPERPARAMETER_SPACE = {
    "ASPECT_RATIO": [48, 64, 80],
    "HEAD_DIM": [64, 128],
    "DEPTH": [6, 8, 10, 12],
    "TOTAL_BATCH_SIZE": [2**18, 2**19, 2**20],
    "DEVICE_BATCH_SIZE": [64, 128, 256],
    "EMBEDDING_LR": [0.3, 0.6, 1.0],
    "UNEMBEDDING_LR": [0.002, 0.004, 0.008],
    "MATRIX_LR": [0.02, 0.04, 0.08],
    "SCALAR_LR": [0.25, 0.5, 1.0],
    "WEIGHT_DECAY": [0.1, 0.2, 0.3],
    "WARMUP_RATIO": [0.0, 0.05, 0.1],
    "WARMDOWN_RATIO": [0.3, 0.5, 0.7],
    "FINAL_LR_FRAC": [0.0, 0.1],
    "WINDOW_PATTERN": ["SSSL", "L"],
}
```

**What to do:** Define the same search space in Rust and implement a strategy that systematically explores it, one variable at a time, tracking which combinations have been tried.

### 8. No Architectural Modification Library

karpathy/autoresearch has a library of code transformations:

```python
ARCHITECTURAL_IDEAS = [
    ("replace ReLU^2 with GELU in MLP",
     lambda code: code.replace("F.relu(x).square()", "F.gelu(x)")),
    ("replace pre-norm with post-norm",
     lambda code: _apply_post_norm(code)),
    ("remove value embeddings",
     lambda code: _remove_value_embeddings(code)),
    ("add residual dropout of 0.1",
     lambda code: _add_dropout(code, 0.1)),
    // ... 15+ more transformations
]
```

**What to do:** Implement these as string-transformation functions in Rust. These are fragile (string-based) but match the original design. A more robust approach would use a proper AST manipulation library, but for parity with the original, string replacement is acceptable.

```rust
fn apply_gelu_activation(code: &str) -> String {
    code.replace("F.relu(x).square()", "F.gelu(x)")
}

fn apply_post_norm(code: &str) -> String {
    let old1 = "x = x + self.attn(norm(x), ve, cos_sin, window_size)";
    let new1 = "x = norm(x + self.attn(x, ve, cos_sin, window_size))";
    // ... also fix MLP norm
    code.replace(old1, new1)
}

fn remove_value_embeddings(code: &str) -> String {
    // Remove ve_gate, value_embeds, has_ve function, ve forward pass
    // This is ~15 separate string replacements
}
```

---

## P2 — Medium Priority Features

### 9. No Analysis/Visualization

karpathy/autoresearch includes `analysis.ipynb` — a Jupyter notebook that loads `results.tsv` and produces plots of val_bpb over experiments, keeps vs discards, etc.

**What to do:** Either:
- Add a Rust-based analysis command that generates ASCII plots in the terminal
- Or add an `export` command that generates a JSON/CSV for external analysis
- Or embed a simple `analysis` subcommand that prints summary statistics

```rust
fn analyze_results(results: &[ExperimentResult]) {
    let kept: Vec<_> = results.iter().filter(|r| r.status == Keep).collect();
    if kept.is_empty() { return; }
    let baseline = kept.first().unwrap();
    let best = kept.iter().min_by(|a, b| a.val_bpb.partial_cmp(&b.val_bpb).unwrap()).unwrap();
    println!("Baseline val_bpb: {:.6}", baseline.val_bpb);
    println!("Best val_bpb:     {:.6}", best.val_bpb);
    println!("Improvement:      {:.6}", baseline.val_bpb - best.val_bpb);
}
```

### 10. No Program.md Concept

karpathy/autoresearch uses `program.md` as a "skill file" — a markdown document that instructs the LLM agent on how to conduct research. It defines:

- Setup steps (branch creation, data verification)
- Experimentation rules (what can/cannot be modified)
- Output format (how to parse and log results)
- The experiment loop (LOOP FOREVER: tune → commit → run → parse → keep/discard)

ReagentAutoResearch has system prompts hardcoded in each mode's `.rs` file.

**What to do:** Make the research program configurable via a `program.md` file that the agent reads as part of its instructions. This could be a new mode or an extension to the existing `Custom` mode.

### 11. No Crash Recovery / Timeout Handling

karpathy/autoresearch handles:
- NaN/exploding loss (prints "FAIL" and exits)
- Python tracebacks (reads tail of output)
- OOM errors
- Timeouts (>10 min → kill and discard)
- Consecutive failure limits (stops after 10 consecutive failures)

**What to do:** Implement robust error handling in the experiment runner:

```rust
enum ExperimentOutcome {
    Success { val_bpb: f64, memory_gb: f64, /* ... */ },
    NaNExplodingLoss,
    Crash { tail: String },
    Timeout,
    InfrastructureError { message: String },
}
```

### 12. No "Simplicity Criterion" Enforcement

karpathy/autoresearch's `program.md` includes a simplicity criterion:

> *All else being equal, simpler is better. A small improvement that adds ugly complexity is not worth it. ... A 0.001 val_bpb improvement that adds 20 lines of hacky code? Probably not worth it.*

**What to do:** Track code complexity (lines added/removed, cyclomatic complexity, or just diff size) and factor it into the keep/discard decision. This is a nice-to-have that could be implemented as a weighted score.

---

## P3 — Nice-to-Haves & Polish

### 13. Multi-Agent Research Swarm

The karpathy/autoresearch README hints at the vision:

> *"Research is now entirely the domain of autonomous swarms of AI agents running across compute cluster megastructures in the skies."*

ReagentAutoResearch already has a multi-agent architecture. Extending it to support:
- Multiple agents running experiments in parallel on different GPUs
- A "chief researcher" that delegates to "experiment runners"
- Shared results database
- Conflict resolution (two agents can't edit train.py simultaneously)

### 14. Experiment Result Caching

If the same hyperparameter combination is tried twice (e.g., across different branches), cache the result to avoid re-running.

### 15. Training Progress Visualization

The autoresearch training loop prints real-time progress:

```
step 00042 (14.0%) | loss: 3.245678 | lrm: 1.00 | dt: 314ms | tok/sec: 1,668,789 | mfu: 39.8% | epoch: 1 | remaining: 258s
```

**What to do:** Stream this output to the TUI in real-time during training, with a progress bar and live metrics.

### 16. Checkpoint / Resume Support

If the experiment loop is interrupted (power failure, crash), resume from the last logged experiment rather than starting over.

### 17. Multi-GPU / Multi-Node Support

The current autoresearch is single-GPU. The vision is multi-GPU clusters. ReagentAutoResearch could add:
- GPU discovery and allocation
- Distributed experiment execution
- Results aggregation

### 18. Experiment Budget Planning

Given `--max-experiments N` and 5 min/experiment, estimate total runtime and display it:

```
📋 Experiment Plan: 100 experiments × 5 min = ~8.3 hours
   Estimated completion: 6:45 AM
```

### 19. Web Dashboard / Export

Export experiment results as:
- HTML report with plots
- JSON for external tools
- Markdown summary for sharing

### 20. Automated Paper Reference Integration

The `program.md` mentions:
> *"If you run out of ideas, think harder — read papers referenced in the code"*

ReagentAutoResearch's Scientific Literature Mining mode could be integrated to automatically search arXiv for relevant papers and suggest new experiment ideas based on them.

---

## Summary Table

| # | Feature | karpathy/autoresearch | ReagentAutoResearch | Priority |
|---|---------|---------------------|-------------------|----------|
| 1 | LLM training infrastructure | ✅ `train.py`, `prepare.py` | ❌ Missing entirely | **P0** |
| 2 | Automated experiment loop | ✅ `research.py` | ❌ Missing | **P0** |
| 3 | Result parsing & comparison | ✅ `results.tsv`, val_bpb tracking | ❌ Missing | **P0** |
| 4 | Git experiment branching | ✅ `autoresearch/<date>` branches | ❌ Missing | **P0** |
| 5 | Fixed time budget execution | ✅ 5 min wall clock | ❌ Missing | **P1** |
| 6 | Training environment setup | ✅ `uv run prepare.py` | ❌ Missing | **P1** |
| 7 | Hyperparameter search space | ✅ 14 parameters × multiple values | ❌ Missing | **P1** |
| 8 | Architectural modifications | ✅ 15+ code transformations | ❌ Missing | **P1** |
| 9 | Analysis & visualization | ✅ `analysis.ipynb` | ❌ Missing | **P2** |
| 10 | Configurable `program.md` | ✅ Markdown skill file | ❌ Hardcoded prompts | **P2** |
| 11 | Crash recovery & timeouts | ✅ NaN, OOM, traceback handling | ❌ Missing | **P2** |
| 12 | Simplicity criterion | ✅ Diff-size awareness | ❌ Missing | **P2** |
| 13 | Multi-agent swarm | ❌ (vision only) | 🟡 Architecture exists | **P3** |
| 14 | Result caching | ❌ | ❌ Missing | **P3** |
| 15 | Training progress in TUI | ❌ (terminal only) | 🟡 TUI exists but unused | **P3** |
| 16 | Checkpoint/resume | ❌ | ❌ Missing | **P3** |
| 17 | Multi-GPU support | ❌ | ❌ Missing | **P3** |
| 18 | Budget planning | ❌ | ❌ Missing | **P3** |
| 19 | Web dashboard | ❌ | ❌ Missing | **P3** |
| 20 | Paper-integrated ideation | ❌ | 🟡 SciLit mode exists | **P3** |

**Legend:** ✅ = Present, ❌ = Missing, 🟡 = Partial

---

## Architectural Notes

### What ReagentAutoResearch Already Does Well (that autoresearch doesn't have)

1. **Beautiful TUI** — ratatui-based terminal UI with scrolling, markdown rendering, status bar, config screen
2. **Multi-modal research** — 5 research modes (General, Scientific, Codebase, Competitive, Custom)
3. **Tool ecosystem** — grep, file reader, patch, write, git tools, bash, arXiv search
4. **Notification system** — real-time streaming of agent output to TUI
5. **MCP integration** — Crawlberg web scraping via Docker
6. **Config management** — TOML config file with LLM provider settings
7. **Async architecture** — tokio-based background agent tasks
8. **Path safety** — sandboxed file editing within project root

### Suggested Architecture for Adding Autoresearch Mode

```
src/agent/modes/autoresearch/
├── mod.rs              # Mode entry point (run function)
├── strategy.rs         # ResearchStrategy (idea generation)
├── experiment.rs       # Experiment runner (subprocess, parsing)
├── results.rs          # ResultsTracker (TSV I/O, comparison)
├── git_ops.rs          # Git branching/committing/reset
├── transforms.rs       # Code transformations (architectural ideas)
├── hparam_space.rs     # Hyperparameter search space definitions
└── train_template.rs   # Baseline train.py content (or path to it)
```

The mode would:
1. Verify the training environment (Python, uv, GPU, data)
2. Create an experiment branch
3. Run the baseline experiment
4. Loop: generate idea → apply to train.py → commit → run → parse → keep/discard
5. Report summary

The TUI would show real-time experiment progress (current idea, training output, best val_bpb so far).

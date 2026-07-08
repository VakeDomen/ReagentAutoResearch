# Plan: Adding Autoresearch Mode to ReagentAutoResearch

This plan bridges the gap identified in `TODO.md` between **ReagentAutoResearch** (a Rust/TUI multi-agent research platform) and **karpathy/autoresearch** (a Python autonomous LLM pretraining experiment loop). The goal is to add a new `Autoresearch` research mode that replicates the core functionality of karpathy/autoresearch while leveraging ReagentAutoResearch's existing TUI, agent framework, and tool ecosystem.

---

## Architecture Overview

```
src/agent/modes/autoresearch/
├── mod.rs              # Mode entry point (run function), TUI experiment display
├── strategy.rs         # Idea generation strategy (hyperparams → arch → evolutionary)
├── experiment.rs       # Experiment runner (subprocess execution, timeout, output parsing)
├── results.rs          # ResultsTracker (TSV I/O, best-so-far comparison)
├── git_ops.rs          # Git branching/committing/reset for experiment tracking
├── transforms.rs       # Code transformations (architectural modifications)
└── hparam_space.rs     # Hyperparameter search space definitions
```

The mode will:
1. Verify the training environment (Python, uv, GPU, data)
2. Create an experiment branch (`autoresearch/<date>`)
3. Run the baseline experiment
4. Loop: generate idea → apply to `train.py` → git commit → run → parse → keep/discard
5. Report summary

---

## Phase 0: Foundation & Scaffolding (Estimated: 2-3 days)

### 0.1 — Register `Autoresearch` mode in the type system

**Files:**
- `src/agent/types.rs`

**Changes:**
- Add `Autoresearch` variant to `ResearchMode` enum
- Add label/description/all() entries
- Add `run` dispatch in `agent/mod.rs::run_mode()`

### 0.2 — Create mode module skeleton

**Files:**
- `src/agent/modes/autoresearch/mod.rs`
- `src/agent/modes/mod.rs` (add `pub mod autoresearch;`)

**Changes:**
- Stub `run()` function that returns a placeholder message
- Verify the module compiles and the mode appears in the TUI mode list

### 0.3 — Add `autoresearch` config section

**Files:**
- `src/config.rs`

**Changes:**
- Add `AutoresearchConfig` struct with fields:
  - `training_repo_path: Option<String>` — path to the cloned autoresearch repo (default: `~/.cache/autoresearch/repo`)
  - `experiment_timeout_seconds: u64` — max wall clock per experiment (default: 600)
  - `max_experiments: u32` — max experiments before stopping (default: 100)
  - `max_consecutive_failures: u32` — stop after N consecutive crashes (default: 10)
- Add to `AppConfig` with TOML defaults

### 0.4 — Add `Autoresearch` to TUI mode list

**Files:**
- `src/tui/screens/mode_select.rs` (no change needed — uses `ResearchMode::all()`)
- `src/tui/screens/research_session.rs` (verify it renders correctly)

**Verification:**
- `cargo check` succeeds
- Mode appears in the selection list with label "Autoresearch" and description

---

## Phase 1: Training Environment Setup (Estimated: 2-3 days)

### 1.1 — Training repo cloning/setup tool

**Files:**
- `src/agent/modes/autoresearch/mod.rs`
- New: `src/agent/tools/autoresearch_setup.rs` (or inline in the mode)

**Changes:**
- Add a `setup_training_environment()` async function that:
  1. Checks if `uv` is installed (run `uv --version`)
  2. Checks if CUDA is available (run `python3 -c "import torch; print(torch.cuda.is_available())"`)
  3. Clones karpathy/autoresearch if not present at `training_repo_path`
  4. Runs `uv sync` to install dependencies
  5. Runs `uv run prepare.py` to download data and train tokenizer
  6. Returns status struct with results

### 1.2 — Environment verification at mode start

**Files:**
- `src/agent/modes/autoresearch/mod.rs`

**Changes:**
- At the start of `run()`, call `setup_training_environment()`
- Send progress messages to TUI via `message_tx`
- If setup fails, return an error with guidance for the user

### 1.3 — Add `uv` and Python to the bash tool CWD

**Files:**
- `src/agent/modes/autoresearch/mod.rs`

**Changes:**
- Create a bash tool configured with CWD set to the training repo path
- This bash tool will be used by the agent to run experiments

**Verification:**
- Mode can be started, environment verification runs, status messages appear in TUI
- If the autoresearch repo doesn't exist, it gets cloned

---

## Phase 2: Core Experiment Loop (Estimated: 4-5 days)

### 2.1 — Experiment runner (subprocess + parsing)

**Files:**
- New: `src/agent/modes/autoresearch/experiment.rs`

**Changes:**
- `struct ExperimentRunner` with method `run_experiment(command, timeout) -> ExperimentOutcome`
- Use `tokio::process::Command` with timeout via `tokio::time::timeout`
- Parse the summary block from stdout:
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
- `enum ExperimentOutcome`:
  - `Success { val_bpb, memory_gb, training_seconds, num_steps, num_params_m, depth, mfu_percent, total_tokens_m }`
  - `NaNExplodingLoss` (detect "FAIL" or NaN in output)
  - `Crash { tail: String }` (detect Python traceback)
  - `Timeout` (exceeded wall clock)
  - `InfrastructureError { message: String }`

### 2.2 — Results tracker (TSV I/O)

**Files:**
- New: `src/agent/modes/autoresearch/results.rs`

**Changes:**
- `struct ExperimentResult` with all parsed fields + `commit: String`, `status: ExperimentStatus`, `description: String`
- `struct ResultsTracker`:
  - `load()` — parse existing `results.tsv`
  - `append(result)` — write a TSV row (append)
  - `is_improvement(val_bpb)` — lower val_bpb is better
  - `best_so_far()` — return the best val_bpb and its description
- TSV format:
  ```
  commit	val_bpb	training_seconds	peak_vram_mb	mfu_percent	total_tokens_M	num_steps	num_params_M	depth	status	description
  ```

### 2.3 — Git operations

**Files:**
- New: `src/agent/modes/autoresearch/git_ops.rs`

**Changes:**
- `fn git_create_branch(repo_path, branch_name)` — `git checkout -b autoresearch/<date>`
- `fn git_commit(repo_path, message)` — `git add train.py && git commit -m "msg"` → returns short hash
- `fn git_reset_hard(repo_path, target)` — `git reset --hard HEAD~1`
- `fn git_get_short_hash(repo_path)` — `git rev-parse --short HEAD`

### 2.4 — Basic experiment loop in `mod.rs`

**Files:**
- `src/agent/modes/autoresearch/mod.rs`

**Changes:**
- After environment setup, implement a basic loop:
  1. Create experiment branch
  2. Run baseline (no changes to train.py)
  3. Parse result, log to TSV
  4. For each subsequent experiment:
     a. Generate an idea (start with simple: change one hyperparameter)
     b. Apply the change to `train.py` (string replacement)
     c. `git commit` with description
     d. Run `uv run train.py` with timeout
     e. Parse result
     f. If improvement → keep (advance branch), log to TSV
     g. If regression/crash → discard (`git reset --hard HEAD~1`), log to TSV
  5. Report summary

**Verification:**
- Full loop runs end-to-end with a real (or mocked) training script
- Results are logged to TSV
- Git branch is created, commits are made, regressions are reverted

---

## Phase 3: Strategy & Idea Generation (Estimated: 3-4 days)

### 3.1 — Hyperparameter search space

**Files:**
- New: `src/agent/modes/autoresearch/hparam_space.rs`

**Changes:**
- Define the full hyperparameter space as a Rust data structure:
  ```rust
  pub struct HyperparameterSpace {
      pub params: Vec<ParamDef>,
  }
  
  pub struct ParamDef {
      pub name: &'static str,       // e.g., "ASPECT_RATIO"
      pub values: Vec<ParamValue>,  // e.g., [48, 64, 80]
  }
  
  pub enum ParamValue {
      Int(i64),
      Float(f64),
      String(String),
  }
  ```
- Implement all 14 parameters from karpathy/autoresearch:
  - `ASPECT_RATIO`: [48, 64, 80]
  - `HEAD_DIM`: [64, 128]
  - `DEPTH`: [6, 8, 10, 12]
  - `TOTAL_BATCH_SIZE`: [2^18, 2^19, 2^20]
  - `DEVICE_BATCH_SIZE`: [64, 128, 256]
  - `EMBEDDING_LR`: [0.3, 0.6, 1.0]
  - `UNEMBEDDING_LR`: [0.002, 0.004, 0.008]
  - `MATRIX_LR`: [0.02, 0.04, 0.08]
  - `SCALAR_LR`: [0.25, 0.5, 1.0]
  - `WEIGHT_DECAY`: [0.1, 0.2, 0.3]
  - `WARMUP_RATIO`: [0.0, 0.05, 0.1]
  - `WARMDOWN_RATIO`: [0.3, 0.5, 0.7]
  - `FINAL_LR_FRAC`: [0.0, 0.1]
  - `WINDOW_PATTERN`: ["SSSL", "L"]
- Implement `fn apply_hyperparameter(code: &str, param: &str, value: &ParamValue) -> String`
  - Uses regex or string replacement to change `PARAM_NAME = <old_value>` to `PARAM_NAME = <new_value>`

### 3.2 — Architectural modification library

**Files:**
- New: `src/agent/modes/autoresearch/transforms.rs`

**Changes:**
- Implement all architectural code transformations as string-replacement functions:
  - `apply_gelu_activation(code)` — replace `F.relu(x).square()` with `F.gelu(x)`
  - `apply_post_norm(code)` — replace pre-norm with post-norm
  - `remove_value_embeddings(code)` — remove ve_gate, value_embeds, has_ve
  - `add_residual_dropout(code, rate)` — add dropout after residual
  - `remove_residual_dropout(code)` — remove dropout
  - `double_mlp_width(code)` — double `MLP_WIDTH` from 4 to 8
  - `add_second_diagonal_attention(code)` — add second window pattern
  - `remove_diagonal_attention(code)` — remove windowed attention
  - `add_shared_qk_rope(code)` — tie RoPE between Q and K
  - `remove_shared_qk_rope(code)` — untie RoPE
  - `add_extra_norm_to_mlp(code)` — add norm before MLP
  - `remove_extra_norm_from_mlp(code)` — remove extra MLP norm
  - `increase_head_dim_to_128(code)` — change HEAD_DIM
  - `decrease_head_dim_to_64(code)` — change HEAD_DIM
  - `use_linear_attention_scaling(code)` — change attention scaling
  - `use_sqrt_attention_scaling(code)` — change attention scaling back
  - `add_embedding_dropout(code)` — add dropout after embedding
  - `remove_embedding_dropout(code)` — remove embedding dropout
- Return `Vec<(&'static str, fn(&str) -> String)>` as a list of (description, transform) pairs

### 3.3 — Research strategy (idea generation)

**Files:**
- New: `src/agent/modes/autoresearch/strategy.rs`

**Changes:**
- `enum Phase { Baseline, HyperparameterSearch, Architectural, Evolutionary }`
- `struct AutoresearchStrategy`:
  - `phase: Phase`
  - `hparam_iterator: Box<dyn Iterator<Item = (String, ParamValue)>>` — flat iteration over all hyperparameter combinations
  - `arch_iterator: Box<dyn Iterator<Item = &'static str>>` — iteration over architectural ideas
  - `best_val_bpb: Option<f64>`
  - `explored_hashes: HashSet<u64>` — hash of explored configs to avoid repeats
  - `consecutive_failures: u32`
- `fn next_idea(&mut self, train_py_content: &str) -> Option<(String, String)>`:
  - Returns `(description, modified_code)` or `None` if exhausted
  - Phase progression: Baseline → HyperparameterSearch → Architectural → Evolutionary
  - Evolutionary phase: random mutations from current best (pick random param, change to random value)

### 3.4 — Wire strategy into experiment loop

**Files:**
- `src/agent/modes/autoresearch/mod.rs`

**Changes:**
- Replace the simple loop from Phase 2 with the full strategy-driven loop
- Add `max_experiments` and `max_consecutive_failures` checks
- Add summary reporting at the end

**Verification:**
- Strategy generates diverse ideas
- Loop runs through all phases
- Results are correctly tracked

---

## Phase 4: TUI Integration & User Experience (Estimated: 2-3 days)

### 4.1 — Real-time experiment progress in TUI

**Files:**
- `src/agent/modes/autoresearch/mod.rs`
- `src/tui/screens/research_session.rs` (minor)

**Changes:**
- Add new `AgentMessage` variants for experiment-specific events:
  - `ExperimentStarted { number: usize, description: String }`
  - `ExperimentCompleted { number: usize, result: String, is_improvement: bool }`
  - `ExperimentProgress { text: String }` — live streaming of training output
  - `BestResult { val_bpb: f64, description: String }`
- Render these in the TUI output pane with color coding:
  - Green for improvements
  - Red for regressions/crashes
  - Yellow for baseline
  - Progress bar for experiment N of M

### 4.2 — Live training output streaming

**Files:**
- `src/agent/modes/autoresearch/experiment.rs`
- `src/agent/modes/autoresearch/mod.rs`

**Changes:**
- Instead of capturing all output at the end, stream stdout lines in real-time
- Use `tokio::process::Command` with `stdout(Stdio::piped())` and read lines as they arrive
- Forward each line to the TUI via `message_tx`
- Still parse the final summary block for results

### 4.3 — Experiment budget display

**Files:**
- `src/agent/modes/autoresearch/mod.rs`

**Changes:**
- At start, calculate and display estimated runtime:
  ```
  📋 Experiment Plan: 100 experiments × 5 min = ~8.3 hours
     Estimated completion: 6:45 AM
  ```
- Show progress: `Experiment 12/100 | Best val_bpb: 0.9979 | 3 improvements, 2 crashes`

### 4.4 — Summary report

**Files:**
- `src/agent/modes/autoresearch/mod.rs`

**Changes:**
- At the end of the loop, generate a summary:
  ```
  📊 Experiment Summary
  ─────────────────────
  Total experiments:  100
  Improvements:       12
  Regressions:        78
  Crashes:            10
  Best val_bpb:       0.9842 (experiment #42: "replace ReLU^2 with GELU")
  Baseline val_bpb:   0.9979
  Improvement:        0.0137
  ```

**Verification:**
- TUI shows real-time progress during experiments
- Color coding works correctly
- Summary is informative

---

## Phase 5: Robustness & Error Handling (Estimated: 2-3 days)

### 5.1 — Crash recovery

**Files:**
- `src/agent/modes/autoresearch/mod.rs`
- `src/agent/modes/autoresearch/experiment.rs`

**Changes:**
- Handle NaN/exploding loss → detect "FAIL" in output, mark as crash
- Handle Python tracebacks → read last 20 lines of stderr
- Handle OOM → detect "CUDA out of memory" in output
- Handle timeout → kill process, mark as timeout
- Handle consecutive failures → stop after `max_consecutive_failures`
- Handle infrastructure errors → report and stop

### 5.2 — Simplicity criterion

**Files:**
- `src/agent/modes/autoresearch/results.rs`
- `src/agent/modes/autoresearch/mod.rs`

**Changes:**
- Track diff size (lines added/removed) for each experiment
- Factor into keep/discard decision:
  - `weighted_score = val_bpb_improvement - complexity_penalty`
  - `complexity_penalty = diff_lines * 0.00001` (tunable)
- Log diff size in TSV

### 5.3 — Checkpoint/resume support

**Files:**
- `src/agent/modes/autoresearch/results.rs`
- `src/agent/modes/autoresearch/mod.rs`

**Changes:**
- On startup, check if `results.tsv` exists in the training repo
- If it does, load the last experiment number and resume from there
- Skip already-explored configurations (using hash set)
- This allows the experiment loop to survive crashes/power failures

### 5.4 — Result caching

**Files:**
- `src/agent/modes/autoresearch/results.rs`

**Changes:**
- Before running an experiment, compute a hash of the current `train.py`
- Check if this hash exists in the results cache
- If yes, skip the experiment and use the cached result
- This prevents redundant runs when the same config is tried again

**Verification:**
- Crash scenarios are handled gracefully
- Simplicity criterion affects keep/discard decisions
- Resuming from a previous session works correctly
- Cached results are used when appropriate

---

## Phase 6: Analysis & Visualization (Estimated: 1-2 days)

### 6.1 — In-TUI analysis command

**Files:**
- `src/agent/modes/autoresearch/mod.rs`
- `src/agent/modes/autoresearch/results.rs`

**Changes:**
- Add `fn analyze_results(results: &[ExperimentResult]) -> String` that returns a formatted analysis:
  - Best/worst/median val_bpb
  - Improvement over baseline
  - Best hyperparameter combination
  - Best architectural modification
  - Success rate by phase
  - ASCII plot of val_bpb over time (simple sparklines)

### 6.2 — Export command

**Files:**
- `src/agent/modes/autoresearch/mod.rs`

**Changes:**
- Add ability to export results as JSON or Markdown
- This can be triggered at the end of the experiment loop or on demand

**Verification:**
- Analysis output is informative and correct
- Export produces valid JSON/Markdown

---

## Phase 7: Polish & Nice-to-Haves (Estimated: 2-3 days)

### 7.1 — `program.md` support

**Files:**
- `src/agent/modes/autoresearch/mod.rs`

**Changes:**
- If a `program.md` file exists in the training repo, read it and include it in the system prompt
- This makes the agent's behavior configurable without recompiling

### 7.2 — Multi-agent experiment swarm (experimental)

**Files:**
- `src/agent/modes/autoresearch/mod.rs`
- `src/agent/modes/autoresearch/strategy.rs`

**Changes:**
- Use ReagentAutoResearch's existing multi-agent architecture to run experiments in parallel
- A "chief" agent generates ideas, dispatches to "worker" agents that run experiments
- Workers report results back to the chief
- Requires careful synchronization (one agent edits train.py at a time)

### 7.3 — Paper-integrated ideation

**Files:**
- `src/agent/modes/autoresearch/strategy.rs`

**Changes:**
- Integrate with the existing `search_arxiv` tool to find papers related to LLM training
- Parse paper abstracts for new experiment ideas
- Add these ideas to the strategy's idea queue

### 7.4 — Web dashboard export

**Files:**
- New: `src/agent/modes/autoresearch/export.rs`

**Changes:**
- Generate an HTML report with plots (using inline SVG or a Rust plotting library)
- Include experiment timeline, improvement chart, best config summary

**Verification:**
- All polish features work correctly
- No regressions in core functionality

---

## Dependency & Risk Analysis

### External Dependencies
| Dependency | Why | Risk |
|---|---|---|
| karpathy/autoresearch repo | Contains `train.py`, `prepare.py`, `train_tokenizer.py` | Repo could change; pin to a specific commit |
| `uv` (Python package manager) | Runs training scripts | Must be installed; check at startup |
| Python 3.10+ with PyTorch 2.9.1 | Training environment | Not our responsibility; verify and guide user |
| CUDA-capable NVIDIA GPU | Training | Not our responsibility; verify and guide user |
| ~10GB disk space for data | Training data download | Warn user at setup |

### Internal Risks
| Risk | Mitigation |
|---|---|
| String-based code transformations are fragile | Test each transform against the baseline `train.py`; add unit tests |
| Training can take hours | Show budget estimate; allow cancellation via TUI |
| Agent could make destructive edits to `train.py` | Git-based safety net; every change is committed and reversible |
| LLM provider costs for agent | Agent only generates ideas (small prompts), not training; training uses local GPU |
| `reagent-rs` API changes | Pin exact git commit in `Cargo.toml` |

### Testing Strategy
- Unit tests for each code transformation (test against known `train.py` content)
- Unit tests for result parsing (test against known output strings)
- Unit tests for strategy iteration (test that all hyperparameters are explored)
- Integration test: run mode against a mock `train.py` that prints known output
- Manual test: run mode against real autoresearch repo (overnight)

---

## Summary Table

| Phase | Focus | Files | Est. Time | Dependencies |
|---|---|---|---|---|
| P0 | Foundation & Scaffolding | types.rs, mod.rs, config.rs | 2-3 days | None |
| P1 | Training Environment Setup | mod.rs, experiment.rs | 2-3 days | P0 |
| P2 | Core Experiment Loop | experiment.rs, results.rs, git_ops.rs, mod.rs | 4-5 days | P1 |
| P3 | Strategy & Idea Generation | hparam_space.rs, transforms.rs, strategy.rs, mod.rs | 3-4 days | P2 |
| P4 | TUI Integration & UX | mod.rs, research_session.rs | 2-3 days | P2 |
| P5 | Robustness & Error Handling | mod.rs, experiment.rs, results.rs | 2-3 days | P2, P3 |
| P6 | Analysis & Visualization | mod.rs, results.rs | 1-2 days | P2 |
| P7 | Polish & Nice-to-Haves | mod.rs, strategy.rs, export.rs | 2-3 days | P3, P6 |

**Total estimated time: 18-26 days**

---

## Quick Start (First Steps)

1. **Add `Autoresearch` variant** to `ResearchMode` enum in `src/agent/types.rs`
2. **Create the module directory** `src/agent/modes/autoresearch/`
3. **Add `mod.rs`** with a stub `run()` function
4. **Register the module** in `src/agent/modes/mod.rs`
5. **Add dispatch** in `src/agent/mod.rs::run_mode()`
6. **Verify** with `cargo check` that the mode appears in the TUI
7. **Proceed to Phase 1** — environment setup

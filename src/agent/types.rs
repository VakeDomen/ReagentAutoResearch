use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ResearchMode {
    General,
    Scientific,
    Codebase,
    Competitive,
    Custom,
}

impl ResearchMode {
    pub fn label(&self) -> &str {
        match self {
            ResearchMode::General => "General Research",
            ResearchMode::Scientific => "Scientific Literature Mining",
            ResearchMode::Codebase => "Codebase Research",
            ResearchMode::Competitive => "Competitive Analysis",
            ResearchMode::Custom => "Custom / Freeform",
        }
    }

    pub fn description(&self) -> &str {
        match self {
            ResearchMode::General => "Web research with plan-and-execute + Crawlberg",
            ResearchMode::Scientific => "arXiv search, fetch papers, analyze & synthesize",
            ResearchMode::Codebase => "Code analysis with grep, file, git tools",
            ResearchMode::Competitive => "Structured competitor comparison via web",
            ResearchMode::Custom => "Freeform agent with custom system prompt",
        }
    }

    pub fn all() -> Vec<ResearchMode> {
        vec![
            ResearchMode::General,
            ResearchMode::Scientific,
            ResearchMode::Codebase,
            ResearchMode::Competitive,
            ResearchMode::Custom,
        ]
    }
}

#[derive(Debug, Clone)]
pub enum AgentMessage {
    OutputChunk {
        text: String,
    },
    StepStarted {
        step_number: usize,
        description: String,
    },
    StepCompleted {
        step_number: usize,
        result_summary: String,
    },
    ToolCalled {
        tool_name: String,
        args: serde_json::Value,
    },
    ToolResult {
        tool_name: String,
        result: String,
    },
    Completed {
        response: String,
    },
    Error {
        message: String,
    },
}

#[derive(Debug)]
pub enum AgentCommand {
    Start {
        mode: ResearchMode,
        prompt: String,
        system_prompt: Option<String>,
        message_tx: mpsc::Sender<AgentMessage>,
    },
    Cancel,
}

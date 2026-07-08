use crate::agent::flows::build_agent_with_final_answer;
use crate::agent::spawn_notification_forwarder;
use crate::agent::tools::arxiv_tool;
use crate::agent::tools::fetch_url_tool;
use crate::agent::tools::path_safety;
use crate::agent::types::AgentMessage;
use crate::config::AppConfig;
use tokio::sync::mpsc;

pub async fn run(
    config: &AppConfig,
    prompt: &str,
    message_tx: mpsc::Sender<AgentMessage>,
) -> Result<String, Box<dyn std::error::Error + Send>> {
    message_tx
        .send(AgentMessage::StepStarted {
            step_number: 1,
            description: "Scientific Literature Mining - Search Phase".to_string(),
        })
        .await
        .ok();

    let project_root = path_safety::project_root();

    let system_prompt = format!(
        "You are a Scientific Literature Analyst — a systematic research mining specialist. \
         You are operating from the project directory `{}`. Use this context for any file references.\n\
         Follow this structured pipeline:\n\
         1. **Search**: Use the `search_arxiv` tool to find relevant papers. Try multiple query variations \
         (broader/narrower terms, synonyms) to ensure comprehensive coverage.\n\
         2. **Fetch**: For the most promising papers, use web scraping (if available) to retrieve full text, \
         figures, or supplementary materials. Prioritize open-access papers.\n\
         3. **Analyze**: For each paper, extract: (a) core contribution/methodology, (b) key results/findings, \
         (c) limitations, and (d) connections to other papers in the set.\n\
         4. **Synthesize**: Produce a comparative analysis that identifies: trends across papers, \
         conflicting findings, gaps in the literature, and promising future directions.\n\n\
         Always cite papers by title and authors. Present findings in a structured report with \
         sections: Executive Summary, Paper-by-Paper Analysis, Comparative Synthesis, and Recommendations.",
        project_root
    );

    let mcp_servers = config.crawlberg.mcp_server().map(|s| vec![s]);

    let (mut agent, notification_rx) = build_agent_with_final_answer(
        config,
        "Scientific Literature Analyst",
        &system_prompt,
        vec![arxiv_tool(), fetch_url_tool()],
        mcp_servers,
    )
    .await?;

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

use reagent_rs::Tool;
use reagent_rs::ToolExecutionError;
use reagent_rs::tools::ToolBuilder;

use super::arxiv_search;
use super::file_reader;
use super::git_querier;
use super::grep_search;

pub fn grep_tool() -> Tool {
    ToolBuilder::new()
        .function_name("grep_search")
        .function_description("Search file contents using ripgrep. Returns matching lines with filenames and line numbers.")
        .add_required_property("pattern", "string", "The regex pattern to search for")
        .add_required_property("path", "string", "The directory or file path to search in")
        .add_property("include", "string", "Optional file extension filter (e.g. \"rs\" for Rust files)")
        .executor_fn(|args: serde_json::Value| {
            Box::pin(async move {
                let pattern = args["pattern"]
                    .as_str()
                    .ok_or_else(|| ToolExecutionError::ExecutionFailed("missing 'pattern' argument".into()))?;
                let path = args["path"]
                    .as_str()
                    .ok_or_else(|| ToolExecutionError::ExecutionFailed("missing 'path' argument".into()))?;
                let include = args["include"].as_str();
                grep_search(pattern, path, include)
                    .map_err(|e| ToolExecutionError::ExecutionFailed(e.into()))
            })
        })
        .build()
        .unwrap()
}

pub fn file_reader_tool() -> Tool {
    ToolBuilder::new()
        .function_name("read_file")
        .function_description(
            "Read the contents of a file, optionally limiting the number of lines returned.",
        )
        .add_required_property("path", "string", "The absolute path to the file to read")
        .add_property(
            "max_lines",
            "integer",
            "Optional maximum number of lines to return",
        )
        .executor_fn(|args: serde_json::Value| {
            Box::pin(async move {
                let path = args["path"].as_str().ok_or_else(|| {
                    ToolExecutionError::ExecutionFailed("missing 'path' argument".into())
                })?;
                let max_lines = args["max_lines"].as_u64().map(|n| n as usize);
                file_reader(path, max_lines)
                    .map_err(|e| ToolExecutionError::ExecutionFailed(e.into()))
            })
        })
        .build()
        .unwrap()
}

fn grep_search(pattern: &str, path: &str, include: Option<&str>) -> Result<String, String> {
    grep_search::grep_search(pattern, path, include)
}

fn file_reader(path: &str, max_lines: Option<usize>) -> Result<String, String> {
    file_reader::read_file(path, max_lines)
}

pub fn git_log_tool() -> Tool {
    ToolBuilder::new()
        .function_name("git_log")
        .function_description(
            "Show the git commit log for a repository, with graph and decorations.",
        )
        .add_required_property("path", "string", "The path to the git repository")
        .add_property(
            "max_count",
            "integer",
            "Maximum number of commits to show (default: 10)",
        )
        .executor_fn(|args: serde_json::Value| {
            Box::pin(async move {
                let path = args["path"].as_str().ok_or_else(|| {
                    ToolExecutionError::ExecutionFailed("missing 'path' argument".into())
                })?;
                let max_count = args["max_count"].as_u64().unwrap_or(10) as u32;
                git_querier::git_log(path, max_count)
                    .map_err(|e| ToolExecutionError::ExecutionFailed(e.into()))
            })
        })
        .build()
        .unwrap()
}

pub fn git_diff_tool() -> Tool {
    ToolBuilder::new()
        .function_name("git_diff")
        .function_description("Show changes between commits, branches, or the working tree using git diff.")
        .add_required_property("path", "string", "The path to the git repository")
        .add_property("args", "string", "Additional git diff arguments as a space-separated string (e.g. \"HEAD~1 HEAD\" or \"--cached\")")
        .executor_fn(|args: serde_json::Value| {
            Box::pin(async move {
                let path = args["path"]
                    .as_str()
                    .ok_or_else(|| ToolExecutionError::ExecutionFailed("missing 'path' argument".into()))?;
                let args_str = args["args"].as_str().unwrap_or("");
                let diff_args: Vec<&str> = if args_str.is_empty() {
                    vec![]
                } else {
                    args_str.split_whitespace().collect()
                };
                git_querier::git_diff(path, &diff_args)
                    .map_err(|e| ToolExecutionError::ExecutionFailed(e.into()))
            })
        })
        .build()
        .unwrap()
}

pub fn arxiv_tool() -> Tool {
    ToolBuilder::new()
        .function_name("search_arxiv")
        .function_description("Search arXiv for scientific papers by query. Returns titles, authors, publication dates, URLs, and abstracts.")
        .add_required_property("query", "string", "The search query for arXiv papers")
        .add_property("max_results", "integer", "Maximum number of results to return (default: 10)")
        .executor_fn(|args: serde_json::Value| {
            Box::pin(async move {
                let query = args["query"]
                    .as_str()
                    .ok_or_else(|| ToolExecutionError::ExecutionFailed("missing 'query' argument".into()))?;
                let max_results = args["max_results"].as_u64().unwrap_or(10) as u32;
                arxiv_search::search_arxiv(query, max_results)
                    .await
                    .map_err(|e| ToolExecutionError::ExecutionFailed(e.into()))
            })
        })
        .build()
        .unwrap()
}

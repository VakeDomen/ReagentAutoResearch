use reagent_rs::Tool;
use reagent_rs::ToolExecutionError;
use reagent_rs::tools::ToolBuilder;

use super::arxiv_search;
use super::clean_message;
use super::fetch_url;
use super::file_reader;
use super::git_querier;
use super::grep_search;
use super::patch;
use super::write;

pub fn grep_tool() -> Tool {
    ToolBuilder::new()
        .function_name("grep_search")
        .function_description("Search file contents using ripgrep. Returns matching lines with filenames and line numbers. Use output_mode='files' to list matching files only, output_mode='count' for match counts, output_mode='content' (default) for full results. The project root is the working directory.")
        .add_required_property("pattern", "string", "The regex pattern to search for")
        .add_required_property("path", "string", "The directory or file path to search in")
        .add_property("include", "string", "Optional file extension filter (e.g. \"rs\" for Rust files)")
        .add_property("context", "integer", "Number of lines of context before/after each match (default: 0)")
        .add_property("output_mode", "string", "Output format: \"content\" (default, with line numbers), \"files\" (file paths only), or \"count\" (match counts per file)")
        .executor_fn(|args: serde_json::Value| {
            Box::pin(async move {
                let pattern = args["pattern"]
                    .as_str()
                    .ok_or_else(|| ToolExecutionError::ExecutionFailed("missing 'pattern' argument".into()))?;
                let path = args["path"]
                    .as_str()
                    .ok_or_else(|| ToolExecutionError::ExecutionFailed("missing 'path' argument".into()))?;
                let include = args["include"].as_str();
                let context = args["context"].as_u64().map(|n| n as usize);
                let output_mode = args["output_mode"].as_str();
                grep_search::grep_search(pattern, path, include, context, output_mode)
                    .map_err(|e| ToolExecutionError::ExecutionFailed(e.into()))
            })
        })
        .build()
        .unwrap()
}

pub fn file_reader_tool() -> Tool {
    ToolBuilder::new()
        .function_name("read_file")
        .function_description("Read the contents of a file with line numbers. Lines are 1-indexed. Use offset and limit for pagination. The project root is the working directory — use absolute paths or paths relative to the project root.")
        .add_required_property("path", "string", "The absolute path to the file to read")
        .add_property("offset", "integer", "Starting line number (1-indexed, default: 1)")
        .add_property("limit", "integer", "Maximum number of lines to return (default: 500)")
        .executor_fn(|args: serde_json::Value| {
            Box::pin(async move {
                let path = args["path"].as_str().ok_or_else(|| {
                    ToolExecutionError::ExecutionFailed("missing 'path' argument".into())
                })?;
                let offset = args["offset"].as_u64().map(|n| n as usize);
                let limit = args["limit"].as_u64().map(|n| n as usize);
                file_reader::read_file(path, offset, limit)
                    .map_err(|e| ToolExecutionError::ExecutionFailed(e.into()))
            })
        })
        .build()
        .unwrap()
}

pub fn git_log_tool() -> Tool {
    ToolBuilder::new()
        .function_name("git_log")
        .function_description(
            "Show the git commit log for a repository, with graph and decorations. The project root is the working directory.",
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
        .function_description("Show changes between commits, branches, or the working tree using git diff. The project root is the working directory.")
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

pub fn patch_tool() -> Tool {
    ToolBuilder::new()
        .function_name("patch")
        .function_description(
            "Edit a file by replacing an exact block of text with new text. Uses search-and-replace: \
             find `old_string` in the file and replace it with `new_string`. \
             Include 1-2 surrounding lines of context for uniqueness. \
             Fuzzy matching handles whitespace and indentation differences. \
             Returns a unified diff of the change. Undo is available via the undo_patch tool. \
             NOTE: Can only edit files inside the project directory.",
        )
        .add_required_property("path", "string", "The absolute path to the file to edit")
        .add_required_property(
            "old_string",
            "string",
            "The exact text to search for and replace. Include surrounding context lines for uniqueness.",
        )
        .add_required_property(
            "new_string",
            "string",
            "The replacement text.",
        )
        .add_property(
            "replacement_text",
            "string",
            "Optional alternative to `new_string`. If provided, this text will be used as the replacement \
             instead of `new_string`. This allows the model to specify replacement content in a separate \
             parameter for clarity. If both `new_string` and `replacement_text` are provided, `replacement_text` takes precedence.",
        )
        .executor_fn(|args: serde_json::Value| {
            Box::pin(async move {
                let path = args["path"]
                    .as_str()
                    .ok_or_else(|| ToolExecutionError::ExecutionFailed("missing 'path' argument".into()))?;
                let old_string = args["old_string"]
                    .as_str()
                    .ok_or_else(|| ToolExecutionError::ExecutionFailed("missing 'old_string' argument".into()))?;
                let new_string = args["new_string"]
                    .as_str()
                    .ok_or_else(|| ToolExecutionError::ExecutionFailed("missing 'new_string' argument".into()))?;
                // Use replacement_text if provided (takes precedence over new_string)
                let replacement = args["replacement_text"]
                    .as_str()
                    .unwrap_or(new_string);
                let (success, diff) = patch::patch_file(path, old_string, replacement)
                    .map_err(|e| ToolExecutionError::ExecutionFailed(e.into()))?;
                if success {
                    Ok(format!("Patch applied successfully.\n{}", diff))
                } else {
                    Ok(format!("Patch could not be applied.\n{}", diff))
                }
            })
        })
        .build()
        .unwrap()
}

pub fn write_file_tool() -> Tool {
    ToolBuilder::new()
        .function_name("write_file")
        .function_description(
            "Write content to a file, creating it or overwriting it entirely. \
             Use this for creating new files or for large changes (>30% of file). \
             For small edits, prefer the `patch` tool. \
             Returns a unified diff of the written change. \
             NOTE: Can only write files inside the project directory.",
        )
        .add_required_property("path", "string", "The absolute path to the file to write")
        .add_required_property("content", "string", "The complete file content to write")
        .executor_fn(|args: serde_json::Value| {
            Box::pin(async move {
                let path = args["path"].as_str().ok_or_else(|| {
                    ToolExecutionError::ExecutionFailed("missing 'path' argument".into())
                })?;
                let content = args["content"].as_str().ok_or_else(|| {
                    ToolExecutionError::ExecutionFailed("missing 'content' argument".into())
                })?;
                write::write_file(path, content)
                    .map_err(|e| ToolExecutionError::ExecutionFailed(e.into()))
            })
        })
        .build()
        .unwrap()
}

pub fn undo_patch_tool() -> Tool {
    ToolBuilder::new()
        .function_name("undo_patch")
        .function_description(
            "Undo the most recent patch applied to a specific file. \
             Each file has an undo stack of up to 100 previous versions. \
             Call with a path to restore that file's previous state. \
             NOTE: Can only undo files inside the project directory.",
        )
        .add_required_property("path", "string", "The absolute path to the file to restore")
        .executor_fn(|args: serde_json::Value| {
            Box::pin(async move {
                let path = args["path"].as_str().ok_or_else(|| {
                    ToolExecutionError::ExecutionFailed("missing 'path' argument".into())
                })?;
                patch::undo_last_patch(path)
                    .map_err(|e| ToolExecutionError::ExecutionFailed(e.into()))
            })
        })
        .build()
        .unwrap()
}

pub fn fetch_url_tool() -> Tool {
    ToolBuilder::new()
        .function_name("fetch_url")
        .function_description(
            "Fetch the contents of a URL and return the response body as text. \
             Useful for scraping web pages, fetching API responses, or downloading \
             raw text content. Handles redirects (up to 10) and has a 30-second timeout. \
             Automatically detects binary content and warns accordingly. \
             Maximum response size is 1 MB by default.",
        )
        .add_required_property("url", "string", "The URL to fetch (must include http:// or https://)")
        .add_property(
            "max_bytes",
            "integer",
            "Maximum response size in bytes (default: 1048576, i.e. 1 MB)",
        )
        .executor_fn(|args: serde_json::Value| {
            Box::pin(async move {
                let url = args["url"]
                    .as_str()
                    .ok_or_else(|| ToolExecutionError::ExecutionFailed("missing 'url' argument".into()))?;
                let max_bytes = args["max_bytes"].as_u64().map(|n| n as usize);
                fetch_url::fetch_url(url, max_bytes)
                    .await
                    .map_err(|e| ToolExecutionError::ExecutionFailed(e.into()))
            })
        })
        .build()
        .unwrap()
}

#[allow(dead_code)]
pub fn clean_message_from_context_tool() -> Tool {
    clean_message::clean_message_from_context_tool()
}

#[allow(dead_code)]
pub async fn search_arxiv(query: &str, max_results: u32) -> Result<String, String> {
    let url = format!(
        "http://export.arxiv.org/api/query?search_query=all:{}&max_results={}&sortBy=relevance&sortOrder=descending",
        urlencoding(query),
        max_results
    );

    let client = reqwest::Client::new();
    let response = client
        .get(&url)
        .header("User-Agent", "ReagentAutoResearch/1.0")
        .send()
        .await
        .map_err(|e| format!("arXiv request failed: {e}"))?;

    let text = response
        .text()
        .await
        .map_err(|e| format!("Failed to read response: {e}"))?;

    Ok(parse_arxiv_response(&text))
}

fn urlencoding(query: &str) -> String {
    query.replace(' ', "+")
}

fn parse_arxiv_response(xml: &str) -> String {
    let mut results = Vec::new();
    // Simple XML parsing for arXiv response
    for entry in xml.split("<entry>").skip(1) {
        let title = extract_tag(entry, "title").unwrap_or_default();
        let summary = extract_tag(entry, "summary").unwrap_or_default();
        let id = extract_tag(entry, "id").unwrap_or_default();
        let published = extract_tag(entry, "published").unwrap_or_default();
        let authors = extract_authors(entry);

        results.push(format!(
            "Title: {}\nAuthors: {}\nPublished: {}\nURL: {}\nAbstract: {}\n---",
            title, authors, published, id, summary
        ));
    }

    if results.is_empty() {
        "No results found.".to_string()
    } else {
        results.join("\n\n")
    }
}

fn extract_tag<'a>(entry: &'a str, tag: &str) -> Option<String> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    if let Some(start) = entry.find(&open) {
        let content_start = start + open.len();
        if let Some(end) = entry[content_start..].find(&close) {
            let text = &entry[content_start..content_start + end];
            return Some(html_unescape(text.trim()));
        }
    }
    None
}

fn extract_authors(entry: &str) -> String {
    let mut authors = Vec::new();
    for author in entry.split("<author>").skip(1) {
        if let Some(name) = extract_tag(author, "name") {
            authors.push(name);
        }
    }
    authors.join(", ")
}

fn html_unescape(text: &str) -> String {
    text.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace('\n', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

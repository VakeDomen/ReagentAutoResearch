use reqwest::Client;
use std::time::Duration;

/// Fetch the content of a URL and return the response body as text.
/// Respects a configurable max response size (default: 1 MB).
pub async fn fetch_url(
    url: &str,
    max_bytes: Option<usize>,
) -> Result<String, String> {
    let max = max_bytes.unwrap_or(1_048_576); // 1 MB default

    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent("ReagentAutoResearch/0.1 (research agent)")
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {e}"))?;

    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch URL '{url}': {e}"))?;

    let status = response.status();
    if !status.is_success() {
        return Err(format!(
            "HTTP {} {} when fetching '{}'",
            status.as_u16(),
            status.canonical_reason().unwrap_or("Unknown"),
            url
        ));
    }

    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();

    // Warn about binary content types
    let is_text = content_type.starts_with("text/")
        || content_type.contains("json")
        || content_type.contains("xml")
        || content_type.contains("html")
        || content_type.contains("javascript")
        || content_type.contains("yaml")
        || content_type.contains("toml")
        || content_type.contains("csv")
        || content_type.is_empty();

    let bytes = response
        .bytes()
        .await
        .map_err(|e| format!("Failed to read response body: {e}"))?;

    if bytes.len() > max {
        return Err(format!(
            "Response body is {} bytes, which exceeds the maximum of {} bytes. \
             Try a more specific URL or endpoint.",
            bytes.len(),
            max
        ));
    }

    if !is_text {
        return Ok(format!(
            "[Content-Type: {}] Response is {} bytes (binary). \
             To view this content, consider using a different endpoint or tool.",
            content_type,
            bytes.len()
        ));
    }

    let text = String::from_utf8_lossy(&bytes).to_string();
    Ok(format!(
        "URL: {url}\nStatus: {status}\nContent-Type: {content_type}\nSize: {} bytes\n\n{text}",
        bytes.len()
    ))
}

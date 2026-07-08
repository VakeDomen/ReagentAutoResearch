use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

static UNDO_STACK: Mutex<Option<Vec<(String, String)>>> = Mutex::new(None);

pub fn patch_file(
    path: &str,
    old_string: &str,
    new_string: &str,
) -> Result<(bool, String), String> {
    let file_content =
        fs::read_to_string(path).map_err(|e| format!("Failed to read file '{path}': {e}"))?;

    if old_string.is_empty() {
        return Err("old_string must not be empty.".to_string());
    }

    let match_result = find_match(&file_content, old_string);

    match match_result {
        Some((start, end)) => {
            let patched = format!("{}{}{}", &file_content[..start], new_string, &file_content[end..]);
            let diff = compute_diff(path, &file_content, &patched);

            let temp_path = format!("{}.patch_tmp", path);
            let mut temp_file = fs::File::create(&temp_path)
                .map_err(|e| format!("Failed to create temp file: {e}"))?;
            temp_file
                .write_all(patched.as_bytes())
                .map_err(|e| format!("Failed to write temp file: {e}"))?;
            temp_file
                .sync_all()
                .map_err(|e| format!("Failed to sync temp file: {e}"))?;
            fs::rename(&temp_path, path)
                .map_err(|e| format!("Failed to replace file: {e}"))?;

            {
                let mut stack = UNDO_STACK.lock().unwrap();
                let entries = stack.get_or_insert_with(Vec::new);
                entries.push((path.to_string(), file_content));
                if entries.len() > 100 {
                    entries.remove(0);
                }
            }

            Ok((true, diff))
        }
        None => {
            let context = extract_context(&file_content, old_string);
            Err(format!(
                "Could not find matching text in '{}'.\n\
                 Tried: exact match, trimmed match, whitespace-normalized match, \
                 and indentation-relaxed match.\n\
                 Here are the lines near where the first line was searched:\n\
                 {}",
                path, context
            ))
        }
    }
}

fn find_match(content: &str, old_string: &str) -> Option<(usize, usize)> {
    let strategies: &[fn(&str, &str) -> Option<(usize, usize)>] = &[
        exact_match,
        trimmed_match,
        whitespace_normalized_match,
        indentation_relaxed_match,
    ];

    for strategy in strategies {
        if let Some(m) = strategy(content, old_string) {
            return Some(m);
        }
    }
    None
}

fn exact_match(content: &str, old_string: &str) -> Option<(usize, usize)> {
    if let Some(start) = content.find(old_string) {
        Some((start, start + old_string.len()))
    } else {
        None
    }
}

fn trimmed_match(content: &str, old_string: &str) -> Option<(usize, usize)> {
    let trimmed_old: String = old_string
        .lines()
        .map(|l| l.trim_end())
        .collect::<Vec<_>>()
        .join("\n");

    if trimmed_old == old_string {
        return None;
    }

    let trimmed_content: String = content
        .lines()
        .map(|l| l.trim_end())
        .collect::<Vec<_>>()
        .join("\n");

    if let Some(start) = trimmed_content.find(&trimmed_old) {
        let end = start + trimmed_old.len();
        let orig_start = byte_offset_of_trimmed(content, &trimmed_content, start);
        let orig_end = byte_offset_of_trimmed(content, &trimmed_content, end);
        Some((orig_start, orig_end))
    } else {
        None
    }
}

fn whitespace_normalized_match(content: &str, old_string: &str) -> Option<(usize, usize)> {
    let normalize = |s: &str| -> String {
        s.lines()
            .map(|l| {
                l.split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect::<Vec<_>>()
            .join("\n")
    };

    let norm_old = normalize(old_string);
    let norm_content = normalize(content);

    if let Some(norm_start) = norm_content.find(&norm_old) {
        let norm_end = norm_start + norm_old.len();

        let before_norm = &norm_content[..norm_start];
        let orig_start = count_bytes_in_original(content, before_norm);

        let matched_norm = &norm_content[norm_start..norm_end];
        let orig_end = orig_start + count_bytes_in_original(&content[orig_start..], matched_norm);

        Some((orig_start, orig_end))
    } else {
        None
    }
}

fn indentation_relaxed_match(content: &str, old_string: &str) -> Option<(usize, usize)> {
    let strip_leading = |s: &str| -> String {
        s.lines()
            .map(|l| l.trim_start())
            .collect::<Vec<_>>()
            .join("\n")
    };

    let stripped_old = strip_leading(old_string);
    let stripped_content = strip_leading(content);

    if stripped_old == strip_leading(old_string) {
        return None;
    }

    if let Some(start) = stripped_content.find(&stripped_old) {
        let end = start + stripped_old.len();
        let orig_start = byte_offset_of_stripped(content, &stripped_content, start);
        let orig_end = byte_offset_of_stripped(content, &stripped_content, end);
        Some((orig_start, orig_end))
    } else {
        None
    }
}

fn byte_offset_of_trimmed(original: &str, trimmed: &str, trimmed_offset: usize) -> usize {
    let _trimmed_prefix = &trimmed[..trimmed_offset];
    let orig_lines: Vec<&str> = original.lines().collect();
    let trimmed_lines: Vec<&str> = trimmed.lines().collect();

    let mut orig_byte = 0usize;
    let mut trimmed_byte = 0usize;

    for i in 0..std::cmp::min(orig_lines.len(), trimmed_lines.len()) {
        let o_len = orig_lines[i].len();
        let t_len = trimmed_lines[i].len();
        let newline = 1;

        if trimmed_byte + t_len + newline > trimmed_offset {
            let within_line = trimmed_offset - trimmed_byte;
            return orig_byte + within_line;
        }

        orig_byte += o_len + newline;
        trimmed_byte += t_len + newline;
    }

    trimmed_offset
}

fn byte_offset_of_stripped(original: &str, stripped: &str, stripped_offset: usize) -> usize {
    let orig_lines: Vec<&str> = original.lines().collect();
    let stripped_lines: Vec<&str> = stripped.lines().collect();

    let mut orig_byte = 0usize;
    let mut stripped_byte = 0usize;

    for i in 0..std::cmp::min(orig_lines.len(), stripped_lines.len()) {
        let o_len = orig_lines[i].len();
        let s_len = stripped_lines[i].len();
        let newline = 1;

        if stripped_byte + s_len + newline > stripped_offset {
            let within_line = stripped_offset - stripped_byte;
            let leading_ws = o_len - s_len;
            return orig_byte + leading_ws + within_line;
        }

        orig_byte += o_len + newline;
        stripped_byte += s_len + newline;
    }

    stripped_offset
}

fn count_bytes_in_original(original: &str, norm_prefix: &str) -> usize {
    let orig_lines: Vec<&str> = original.lines().collect();
    let norm_lines: Vec<&str> = norm_prefix.lines().collect();

    let mut orig_byte = 0usize;
    let mut norm_byte = 0usize;

    for i in 0..std::cmp::min(orig_lines.len(), norm_lines.len()) {
        let o_line = orig_lines[i];
        let n_line = norm_lines[i];
        let newline = 1;

        let o_words: Vec<&str> = o_line.split_whitespace().collect();
        let n_words: Vec<&str> = n_line.split_whitespace().collect();

        let n_text_len: usize = n_words.iter().map(|w| w.len()).sum::<usize>() + n_words.len().saturating_sub(1);
        let n_total = n_text_len + newline;

        if norm_byte + n_total > norm_prefix.len() {
            let within_norm = norm_prefix.len() - norm_byte;
            let mut o_byte_in_line = 0usize;
            let mut n_byte_in_line = 0usize;
            for wi in 0..std::cmp::min(o_words.len(), n_words.len()) {
                let o_w = o_words[wi];
                let n_w = n_words[wi];
                let space = if wi > 0 { 1 } else { 0 };
                if n_byte_in_line + n_w.len() + space > within_norm {
                    return orig_byte + o_byte_in_line + (within_norm - n_byte_in_line);
                }
                o_byte_in_line += o_w.len() + space;
                n_byte_in_line += n_w.len() + space;
            }
            return orig_byte + o_byte_in_line;
        }

        orig_byte += o_line.len() + newline;
        norm_byte += n_total;
    }

    norm_prefix.len()
}

fn extract_context(content: &str, old_string: &str) -> String {
    let first_line = old_string.lines().next().unwrap_or(old_string);
    let search = first_line.trim();

    for (i, line) in content.lines().enumerate() {
        if line.contains(search) {
            let start = i.saturating_sub(2);
            let end = std::cmp::min(i + 3, content.lines().count());
            let lines: Vec<String> = content
                .lines()
                .skip(start)
                .take(end - start)
                .enumerate()
                .map(|(j, l)| {
                    let line_num = start + j + 1;
                    if start + j == i {
                        format!("{}: > {}", line_num, l)
                    } else {
                        format!("{}:   {}", line_num, l)
                    }
                })
                .collect();
            return lines.join("\n");
        }
    }

    let preview: String = old_string.lines().take(3).collect::<Vec<_>>().join("\n");
    format!(
        "Could not locate any line containing text from the search string.\n\
         First 3 lines of search string:\n{}",
        preview
    )
}

fn compute_diff(path: &str, original: &str, patched: &str) -> String {
    let orig_lines: Vec<&str> = original.lines().collect();
    let patched_lines: Vec<&str> = patched.lines().collect();

    let mut result = format!("--- a/{}\n+++ b/{}\n", path, path);

    let max = std::cmp::max(orig_lines.len(), patched_lines.len());
    let mut hunk_start = 0usize;
    let mut in_hunk = false;

    for i in 0..max {
        let orig_line = orig_lines.get(i).copied().unwrap_or("");
        let patched_line = patched_lines.get(i).copied().unwrap_or("");
        let changed = orig_line != patched_line;

        if changed && !in_hunk {
            in_hunk = true;
            hunk_start = i;
        } else if !changed && in_hunk && i - hunk_start >= 6 {
            emit_hunk(&mut result, path, hunk_start, i - 3, &orig_lines, &patched_lines);
            hunk_start = i;
            in_hunk = false;
        }
    }

    if in_hunk {
        emit_hunk(&mut result, path, hunk_start, max, &orig_lines, &patched_lines);
    }

    if result.lines().count() <= 4 {
        result.push_str("(no changes)\n");
    }

    result
}

fn emit_hunk(
    result: &mut String,
    _path: &str,
    start: usize,
    end: usize,
    orig_lines: &[&str],
    patched_lines: &[&str],
) {
    let context_before = 3usize;
    let hunk_orig_start = start.saturating_sub(context_before);
    let hunk_patched_start = start.saturating_sub(context_before);
    let hunk_end = std::cmp::min(end + context_before, std::cmp::max(orig_lines.len(), patched_lines.len()));

    let orig_count = hunk_end - hunk_orig_start;
    let patched_count = hunk_end - hunk_patched_start;

    result.push_str(&format!(
        "@@ -{},{} +{},{} @@\n",
        hunk_orig_start + 1,
        orig_count,
        hunk_patched_start + 1,
        patched_count
    ));

    for i in hunk_orig_start..hunk_end {
        let orig = orig_lines.get(i).copied().unwrap_or("");
        let patched = patched_lines.get(i).copied().unwrap_or("");

        if orig == patched {
            result.push_str(&format!(" {}\n", orig));
        } else {
            if i < orig_lines.len() {
                result.push_str(&format!("-{}\n", orig));
            }
            if i < patched_lines.len() {
                result.push_str(&format!("+{}\n", patched));
            }
        }
    }
}

pub fn undo_last_patch(path: &str) -> Result<String, String> {
    let mut stack = UNDO_STACK.lock().unwrap();
    let entries = stack.as_mut().ok_or("No undo history available.")?;

    let pos = entries.iter().rposition(|(p, _)| p == path);
    match pos {
        Some(idx) => {
            let (_, old_content) = entries.remove(idx);
            fs::write(path, &old_content)
                .map_err(|e| format!("Failed to restore file: {e}"))?;
            Ok(format!("Restored '{}' to previous state.", path))
        }
        None => Err(format!("No undo history for '{}'.", path)),
    }
}

#[allow(dead_code)]
pub fn undo_all_patches() -> Result<String, String> {
    let mut stack = UNDO_STACK.lock().unwrap();
    let entries = stack.take().ok_or("No undo history available.")?;

    let mut count = 0usize;
    for (path, content) in entries.iter().rev() {
        if Path::new(path).exists() {
            if fs::write(path, content).is_ok() {
                count += 1;
            }
        }
    }

    Ok(format!("Restored {} files to previous state.", count))
}

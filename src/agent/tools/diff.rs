#[derive(Debug, Clone, PartialEq, Eq)]
enum DiffOp<'a> {
    Equal(&'a str),
    Delete(&'a str),
    Insert(&'a str),
}

pub fn unified_diff(path: &str, original: &str, updated: &str) -> String {
    let original_lines = split_lines(original);
    let updated_lines = split_lines(updated);
    let ops = diff_ops(&original_lines, &updated_lines);
    let hunks = build_hunks(&ops, 3);

    let mut result = format!("--- a/{path}\n+++ b/{path}\n");
    if hunks.is_empty() {
        result.push_str("(no changes)\n");
        return result;
    }

    for hunk in hunks {
        result.push_str(&format!(
            "@@ -{},{} +{},{} @@\n",
            hunk.old_start, hunk.old_count, hunk.new_start, hunk.new_count
        ));
        for op in hunk.ops {
            match op {
                DiffOp::Equal(line) => {
                    result.push(' ');
                    result.push_str(line);
                }
                DiffOp::Delete(line) => {
                    result.push('-');
                    result.push_str(line);
                }
                DiffOp::Insert(line) => {
                    result.push('+');
                    result.push_str(line);
                }
            }
            result.push('\n');
        }
    }

    result
}

fn split_lines(text: &str) -> Vec<&str> {
    if text.is_empty() {
        Vec::new()
    } else {
        text.lines().collect()
    }
}

fn diff_ops<'a>(original: &'a [&'a str], updated: &'a [&'a str]) -> Vec<DiffOp<'a>> {
    let mut lcs = vec![vec![0usize; updated.len() + 1]; original.len() + 1];

    for i in (0..original.len()).rev() {
        for j in (0..updated.len()).rev() {
            lcs[i][j] = if original[i] == updated[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }

    let mut ops = Vec::new();
    let mut i = 0usize;
    let mut j = 0usize;
    while i < original.len() && j < updated.len() {
        if original[i] == updated[j] {
            ops.push(DiffOp::Equal(original[i]));
            i += 1;
            j += 1;
        } else if lcs[i + 1][j] >= lcs[i][j + 1] {
            ops.push(DiffOp::Delete(original[i]));
            i += 1;
        } else {
            ops.push(DiffOp::Insert(updated[j]));
            j += 1;
        }
    }

    while i < original.len() {
        ops.push(DiffOp::Delete(original[i]));
        i += 1;
    }
    while j < updated.len() {
        ops.push(DiffOp::Insert(updated[j]));
        j += 1;
    }

    ops
}

struct Hunk<'a> {
    old_start: usize,
    old_count: usize,
    new_start: usize,
    new_count: usize,
    ops: Vec<DiffOp<'a>>,
}

fn build_hunks<'a>(ops: &[DiffOp<'a>], context: usize) -> Vec<Hunk<'a>> {
    let mut hunks = Vec::new();
    let mut old_line = 1usize;
    let mut new_line = 1usize;
    let mut pending_context: Vec<DiffOp<'a>> = Vec::new();
    let mut active: Option<Hunk<'a>> = None;
    let mut trailing_context = 0usize;

    for op in ops {
        let is_change = !matches!(op, DiffOp::Equal(_));
        if is_change && active.is_none() {
            let old_context = count_old_lines(&pending_context);
            let new_context = count_new_lines(&pending_context);
            active = Some(Hunk {
                old_start: old_line.saturating_sub(old_context).max(1),
                old_count: 0,
                new_start: new_line.saturating_sub(new_context).max(1),
                new_count: 0,
                ops: pending_context.clone(),
            });
        }

        if let Some(hunk) = active.as_mut() {
            hunk.ops.push(op.clone());
            match op {
                DiffOp::Equal(_) => {
                    hunk.old_count += 1;
                    hunk.new_count += 1;
                    trailing_context += 1;
                }
                DiffOp::Delete(_) => {
                    hunk.old_count += 1;
                    trailing_context = 0;
                }
                DiffOp::Insert(_) => {
                    hunk.new_count += 1;
                    trailing_context = 0;
                }
            }

            if trailing_context > context {
                hunk.ops.pop();
                hunk.old_count = hunk.old_count.saturating_sub(1);
                hunk.new_count = hunk.new_count.saturating_sub(1);
                hunks.push(active.take().unwrap());
                pending_context = Vec::new();
                trailing_context = 0;
            }
        } else if matches!(op, DiffOp::Equal(_)) {
            pending_context.push(op.clone());
            if pending_context.len() > context {
                pending_context.remove(0);
            }
        }

        match op {
            DiffOp::Equal(_) => {
                old_line += 1;
                new_line += 1;
            }
            DiffOp::Delete(_) => old_line += 1,
            DiffOp::Insert(_) => new_line += 1,
        }
    }

    if let Some(hunk) = active {
        hunks.push(hunk);
    }

    hunks
}

fn count_old_lines(ops: &[DiffOp<'_>]) -> usize {
    ops.iter()
        .filter(|op| matches!(op, DiffOp::Equal(_) | DiffOp::Delete(_)))
        .count()
}

fn count_new_lines(ops: &[DiffOp<'_>]) -> usize {
    ops.iter()
        .filter(|op| matches!(op, DiffOp::Equal(_) | DiffOp::Insert(_)))
        .count()
}

#[cfg(test)]
mod tests {
    use super::unified_diff;

    #[test]
    fn unified_diff_marks_insertions_and_deletions() {
        let diff = unified_diff(
            "src/example.rs",
            "fn main() {\n    old();\n}\n",
            "fn main() {\n    new();\n    extra();\n}\n",
        );

        assert!(diff.contains("--- a/src/example.rs"));
        assert!(diff.contains("+++ b/src/example.rs"));
        assert!(diff.contains("-    old();"));
        assert!(diff.contains("+    new();"));
        assert!(diff.contains("+    extra();"));
    }

    #[test]
    fn unchanged_content_returns_no_changes() {
        let diff = unified_diff("same.txt", "same\n", "same\n");

        assert!(diff.contains("(no changes)"));
    }
}

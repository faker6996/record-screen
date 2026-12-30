//! The bug report as Markdown, ready to paste into GitHub or Jira.

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BugReport {
    pub title: String,
    pub steps: Vec<String>,
    pub expected: String,
    pub actual: String,
    /// The program that has the bug, and its version.
    pub app: String,
    pub os: String,
    pub display: String,
    /// What was recorded: desktop, window or region.
    pub recorded: Option<String>,
    pub recorder_version: Option<String>,
}

/// Empty parts are left out together with their heading.
pub fn to_markdown(report: &BugReport) -> String {
    let mut sections = Vec::new();

    let title = single_line(&report.title);
    if !title.is_empty() {
        sections.push(format!("## {title}"));
    }

    let steps: Vec<String> = report
        .steps
        .iter()
        .map(|step| text_block(step))
        .filter(|step| !step.is_empty())
        .enumerate()
        .map(|(index, step)| list_item(&format!("{}. ", index + 1), &step))
        .collect();
    if !steps.is_empty() {
        sections.push(format!("**Steps to reproduce**\n{}", steps.join("\n")));
    }

    for (heading, text) in [("Expected", &report.expected), ("Actual", &report.actual)] {
        let text = text_block(text);
        if !text.is_empty() {
            sections.push(format!("**{heading}**\n\n{text}"));
        }
    }

    let mut environment = Vec::new();
    for (label, value) in [
        ("App", report.app.as_str()),
        ("OS", report.os.as_str()),
        ("Display", report.display.as_str()),
        ("Recorded", report.recorded.as_deref().unwrap_or_default()),
    ] {
        let value = single_line(value);
        if !value.is_empty() {
            environment.push(format!("- {label}: {value}"));
        }
    }
    let version = single_line(report.recorder_version.as_deref().unwrap_or_default());
    if !version.is_empty() {
        environment.push(format!("- Recorded with Record Screen {version}"));
    }
    if !environment.is_empty() {
        sections.push(format!("**Environment**\n{}", environment.join("\n")));
    }

    if sections.is_empty() {
        return String::new();
    }
    sections.join("\n\n") + "\n"
}

fn single_line(text: &str) -> String {
    keep_tags_visible(&text.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn text_block(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    keep_tags_visible(lines.join("\n").trim_matches('\n'))
        .trim_end()
        .to_string()
}

/// Further lines are indented, or they would end the list and restart its numbers.
fn list_item(marker: &str, text: &str) -> String {
    let indent = " ".repeat(marker.len());
    let mut item = marker.to_string();
    for (index, line) in text.trim_start().lines().enumerate() {
        if index > 0 {
            item.push('\n');
            if !line.is_empty() {
                item.push_str(&indent);
            }
        }
        item.push_str(line);
    }
    item
}

/// GitHub drops what looks like an HTML tag, such as `<Button>`. Code already shows it as typed,
/// and other Markdown is left alone because people use it on purpose.
fn keep_tags_visible(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(position) = rest.find(['`', '<']) {
        result.push_str(&rest[..position]);
        rest = &rest[position..];
        if rest.starts_with('`') {
            let code = code_span_length(rest);
            result.push_str(&rest[..code]);
            rest = &rest[code..];
        } else {
            let next = rest[1..].chars().next();
            let is_link = rest.starts_with("<http://") || rest.starts_with("<https://");
            let is_escaped = result.ends_with('\\');
            let is_tag =
                next.is_some_and(|next| next.is_ascii_alphabetic() || "/!?".contains(next));
            if is_tag && !is_link && !is_escaped {
                result.push('\\');
            }
            result.push('<');
            rest = &rest[1..];
        }
    }
    result.push_str(rest);
    result
}

/// The length of the code that `text` starts with, or of its backticks when they are never closed.
fn code_span_length(text: &str) -> usize {
    let fence = text.bytes().take_while(|byte| *byte == b'`').count();
    let mut position = fence;
    while let Some(offset) = text[position..].find('`') {
        let start = position + offset;
        let run = text[start..]
            .bytes()
            .take_while(|byte| *byte == b'`')
            .count();
        position = start + run;
        if run == fence {
            return position;
        }
    }
    fence
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report() -> BugReport {
        BugReport {
            title: "Save button does nothing".into(),
            steps: vec!["Open Settings".into(), "Press Save".into()],
            expected: "The dialog closes.".into(),
            actual: "Nothing happens.".into(),
            app: "Notes 2.4".into(),
            os: "Ubuntu 26.04 LTS (X11)".into(),
            display: "1920 × 1080 at 100%".into(),
            recorded: Some("window".into()),
            recorder_version: Some("0.1.46".into()),
        }
    }

    #[test]
    fn a_full_report_follows_the_template() {
        assert_eq!(
            to_markdown(&report()),
            "## Save button does nothing\n\
             \n\
             **Steps to reproduce**\n\
             1. Open Settings\n\
             2. Press Save\n\
             \n\
             **Expected**\n\
             \n\
             The dialog closes.\n\
             \n\
             **Actual**\n\
             \n\
             Nothing happens.\n\
             \n\
             **Environment**\n\
             - App: Notes 2.4\n\
             - OS: Ubuntu 26.04 LTS (X11)\n\
             - Display: 1920 × 1080 at 100%\n\
             - Recorded: window\n\
             - Recorded with Record Screen 0.1.46\n"
        );
    }

    #[test]
    fn empty_parts_lose_their_heading() {
        assert_eq!(to_markdown(&BugReport::default()), "");
        let report = BugReport {
            title: "  ".into(),
            steps: vec!["".into(), " \n ".into(), "Only step".into()],
            actual: "It crashes.".into(),
            ..BugReport::default()
        };
        assert_eq!(
            to_markdown(&report),
            "**Steps to reproduce**\n1. Only step\n\n**Actual**\n\nIt crashes.\n"
        );
    }

    #[test]
    fn several_lines_stay_together() {
        let report = BugReport {
            title: "Two\nlines".into(),
            steps: vec!["Run:\r\n\r\n    make  \nWait".into(), "Look".into()],
            expected: "\nFirst\n\nSecond\n\n".into(),
            ..BugReport::default()
        };
        assert_eq!(
            to_markdown(&report),
            "## Two lines\n\n\
             **Steps to reproduce**\n1. Run:\n\n       make\n   Wait\n2. Look\n\n\
             **Expected**\n\nFirst\n\nSecond\n"
        );
    }

    #[test]
    fn tags_stay_visible_and_code_is_not_changed() {
        for (typed, expected) in [
            ("Click <Button> & \"OK\"", "Click \\<Button> & \"OK\""),
            ("`<Button>` and </div>", "`<Button>` and \\</div>"),
            ("``a ` <b>`` <b>", "``a ` <b>`` \\<b>"),
            ("a ` <b>", "a ` \\<b>"),
            (
                "1 < 2, a <- b, <https://a.b>",
                "1 < 2, a <- b, <https://a.b>",
            ),
            ("\\<b> *bold* #1 | $x", "\\<b> *bold* #1 | $x"),
        ] {
            assert_eq!(keep_tags_visible(typed), expected);
        }
        let block = "```\n<b>\n```\n<b>";
        assert_eq!(keep_tags_visible(block), "```\n<b>\n```\n\\<b>");
    }

    #[test]
    fn vietnamese_is_kept_as_typed() {
        let report = BugReport {
            title: "Nút “Lưu” không phản hồi".into(),
            steps: vec!["Mở phần Cài đặt".into(), "Gõ tiếng Việt: ưỡn ẹo 🎥".into()],
            ..BugReport::default()
        };
        assert_eq!(
            to_markdown(&report),
            "## Nút “Lưu” không phản hồi\n\n\
             **Steps to reproduce**\n1. Mở phần Cài đặt\n2. Gõ tiếng Việt: ưỡn ẹo 🎥\n"
        );
    }
}

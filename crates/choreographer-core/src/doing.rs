//! Turns what an agent did into a few words.

use std::path::Path;

/// What a line of activity means, such as "runs cargo test" for `> Bash: cargo test`. A line
/// without a good short form stays as it is.
pub fn short(line: &str, project: &Path) -> String {
    let mut lines = line.lines().map(str::trim);
    let line = lines.find(|line| !line.is_empty()).unwrap_or_default();
    if let Some(command) = line.strip_prefix("$ ") {
        return format!("runs {command}");
    }
    if line == "Turn ended" {
        return "has ended its turn".into();
    }
    let Some(call) = line.strip_prefix("> ") else {
        return line.to_owned();
    };
    let (tool, detail) = call.split_once(": ").unwrap_or((call, ""));
    let detail = without_directories(detail, project);
    let with = |verb: &str| (!detail.is_empty()).then(|| format!("{verb} {detail}"));
    let known = match tool {
        "Bash" | "Shell" => with("runs"),
        "Read" => with("reads"),
        "Write" => with("writes"),
        "Edit" | "MultiEdit" => with("edits"),
        "Grep" | "search" => with("searches for"),
        "Glob" => with("looks for files:"),
        "WebSearch" | "Search" => with("searches the web for"),
        "WebFetch" => with("reads"),
        "report_progress" => Some("reports its progress".into()),
        "report_finding" => with("reports a finding:"),
        "submit_work" => Some("hands in its work".into()),
        "ask_question" => with("asks:"),
        "submit_approach" => Some("hands in its approach".into()),
        "submit_review" => Some("decides about the work".into()),
        "read_plan" | "read_task" | "read_history" => Some("reads the plan".into()),
        "read_documentation" => Some("reads the documentation of Choreographer".into()),
        "read_settings" => Some("reads the settings of Choreographer".into()),
        // Our own line while the planner hands over to a new session.
        "tidy_notes" => Some("tidies its notes".into()),
        "change_plan" => Some("changes the plan".into()),
        "cancel_work" => Some("cancels work".into()),
        "pause_work" => Some("pauses work".into()),
        "resume_work" => Some("resumes work".into()),
        "message_worker" => Some("writes to a worker".into()),
        "answer_question" => Some("answers a worker".into()),
        "ask_user" => Some("asks you".into()),
        "record_decision" => Some("records a decision".into()),
        "change_decision" => Some("changes a decision".into()),
        "remove_decision" => Some("removes a decision".into()),
        "set_draft" => Some("drafts the tasks".into()),
        "withdraw_question" => Some("takes back a question".into()),
        "pass_on_question" => Some("passes a question on to you".into()),
        _ => None,
    };
    known.unwrap_or_else(|| call.to_owned())
}

/// What an agent does at this moment, such as "Running cargo test" for `> Bash: cargo test`.
pub fn doing(line: &str, project: &Path) -> String {
    let text = short(line, project);
    let now = [
        ("runs ", "Running "),
        ("reads ", "Reading "),
        ("writes ", "Writing "),
        ("edits ", "Editing "),
        ("searches ", "Searching "),
        ("looks for files: ", "Looking for files: "),
        ("reports ", "Reporting "),
        ("hands in ", "Handing in "),
        ("asks: ", "Asking: "),
        ("decides ", "Deciding "),
        ("changes ", "Changing "),
        ("cancels ", "Cancelling "),
        ("pauses ", "Pausing "),
        ("resumes ", "Resuming "),
        ("answers ", "Answering "),
        ("passes ", "Passing "),
        ("records ", "Recording "),
        ("removes ", "Removing "),
        ("drafts ", "Drafting "),
        ("asks you", "Asking you"),
        ("takes back ", "Taking back "),
        ("tidies ", "Tidying "),
    ];
    let known = now
        .iter()
        .find_map(|(verb, now)| Some((now, text.strip_prefix(verb)?)));
    match known {
        Some((now, rest)) => format!("{now}{rest}"),
        None => format!("Using {text}"),
    }
}

/// Leaves out where the project is in every line of a text.
pub fn relative(text: &str, project: &Path) -> String {
    let lines = text.lines().map(|line| without_directories(line, project));
    lines.collect::<Vec<_>>().join("\n")
}

/// Leaves out where the project or an agent's copy of it is. Agents name files with the whole path.
fn without_directories(text: &str, project: &Path) -> String {
    let project = format!("{}/", project.display());
    let words = text.split(' ').map(|word| {
        let copy = word.split_once("/worktrees/").and_then(|(before, rest)| {
            // Below it is a directory for the project, and in it one for each copy.
            let mut parts = rest.splitn(3, '/');
            let is_number = parts.next()?.parse::<i64>().is_ok();
            let start = before.find('/').filter(|_| is_number)?;
            Some(format!("{}{}", &before[..start], parts.nth(1)?))
        });
        copy.unwrap_or_else(|| word.replacen(&project, "", 1))
    });
    words.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_lines_become_short_and_others_stay() {
        let copy = "/Users/a/.local/share/choreographer/worktrees/1/planner";
        for (line, expected) in [
            ("> Bash: cargo test", "runs cargo test"),
            ("> Shell: git status", "runs git status"),
            ("$ npm test", "runs npm test"),
            (
                &*format!("> Read: {copy}/src/orders.rs"),
                "reads src/orders.rs",
            ),
            (&*format!("> Bash: cat '{copy}/a b' x"), "runs cat 'a b' x"),
            ("> Edit: /work/demo/src/a.rs", "edits src/a.rs"),
            ("> Read: /etc/worktrees/x", "reads /etc/worktrees/x"),
            ("> Grep: fn: x", "searches for fn: x"),
            ("> submit_work: Done", "hands in its work"),
            ("> report_progress: Half", "reports its progress"),
            ("> report_finding: A bug", "reports a finding: A bug"),
            ("> read_plan", "reads the plan"),
            ("> message_worker: 5", "writes to a worker"),
            ("> TodoWrite", "TodoWrite"),
            ("> Read", "Read"),
            ("> Other: x", "Other: x"),
            ("\nI look around.\nMore", "I look around."),
            ("Turn ended", "has ended its turn"),
            ("Turn failed: overloaded", "Turn failed: overloaded"),
            ("", ""),
        ] {
            assert_eq!(short(line, Path::new("/work/demo")), expected);
        }
    }

    #[test]
    fn what_happens_now_is_a_sentence() {
        for (line, expected) in [
            ("> Bash: cargo test", "Running cargo test"),
            ("$ ./check", "Running ./check"),
            ("> Edit: /work/demo/src/a.rs", "Editing src/a.rs"),
            ("> Grep: fn x", "Searching for fn x"),
            ("> change_plan", "Changing the plan"),
            ("> ask_user", "Asking you"),
            ("> tidy_notes", "Tidying its notes"),
            ("> Agent: Look around", "Using Agent: Look around"),
        ] {
            assert_eq!(doing(line, Path::new("/work/demo")), expected);
        }
        let text = "cat /work/demo/a\ncat /work/demo/b/c";
        assert_eq!(relative(text, Path::new("/work/demo")), "cat a\ncat b/c");
    }
}

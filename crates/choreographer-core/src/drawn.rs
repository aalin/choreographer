//! The plan as the text of a graph, for D2 and Graphviz. Both show the same tasks, boxes, arrows
//! and states.

use crate::graph::{MilestoneId, Progress, Task, TaskId};
use crate::known::Known;
use crate::queue::Queue;
use crate::state::{self, State};
use crate::text::printable;
use std::collections::BTreeMap;
use std::fmt::Write;

/// After how many characters the text of a task goes on in the next line.
const LINE: usize = 32;
/// How many characters a title or a state has at most. The reason for a hold can be long.
const TEXT: usize = 200;
/// The color of text on all backgrounds, which are light.
const TEXT_COLOR: &str = "#1a1a1a";
const BOX_FILL: &str = "#fafafa";
const BOX_BORDER: &str = "#adb5bd";

#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    /// Without boxes for the milestones.
    pub is_flat: bool,
    /// Also the finished tasks.
    pub has_finished: bool,
}

/// What both formats show.
#[derive(Debug)]
pub struct Drawing {
    /// In the order of the plan, each with at least one task.
    boxes: Vec<MilestoneBox>,
    /// The tasks outside of all boxes.
    outside: Vec<Node>,
    /// From a task to one that waits for it.
    arrows: Vec<(TaskId, TaskId)>,
}

#[derive(Debug)]
struct MilestoneBox {
    id: MilestoneId,
    title: String,
    nodes: Vec<Node>,
}

#[derive(Debug)]
struct Node {
    id: TaskId,
    /// The number and the title, and then the state.
    lines: Vec<String>,
    look: Look,
}

/// States with the same color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    Working,
    NeedsYou,
    Waits,
    OnHold,
    Failed,
    Done,
}

impl Look {
    const ALL: [Self; 6] = [
        Self::Working,
        Self::NeedsYou,
        Self::Waits,
        Self::OnHold,
        Self::Failed,
        Self::Done,
    ];

    fn of(state: &State) -> Self {
        match state {
            State::Working
            | State::PreparesApproach
            | State::ResolvesConflicts
            | State::FixesChecksAfterMerge
            | State::FixesCheck
            | State::AgentReviews
            | State::AsksPlanner
            | State::ArchitectDecides
            | State::Merging => Self::Working,
            State::NeedsAnswer | State::NeedsApproval | State::NeedsReview => Self::NeedsYou,
            State::Blocked(_)
            | State::BehindHold(_)
            | State::NeedsInstructions
            | State::PlannerPrepares
            | State::HeldBack(_)
            | State::WaitsForWorker
            | State::Paused
            | State::CannotStart
            | State::LimitReached(_)
            | State::ReviewLimitReached(_)
            | State::WaitsForReviewer
            | State::WaitsForMerge => Self::Waits,
            State::OnHold(_) | State::WorkPaused(_) | State::WorkPausing => Self::OnHold,
            State::Failed => Self::Failed,
            State::Done | State::Cancelled => Self::Done,
        }
    }

    /// The name of its class in D2.
    fn name(self) -> &'static str {
        match self {
            Self::Working => "working",
            Self::NeedsYou => "needs-you",
            Self::Waits => "waits",
            Self::OnHold => "on-hold",
            Self::Failed => "failed",
            Self::Done => "done",
        }
    }

    /// The background and the border.
    fn colors(self) -> (&'static str, &'static str) {
        match self {
            Self::Working => ("#cfe8ff", "#1971c2"),
            Self::NeedsYou => ("#ffe08a", "#b35c00"),
            Self::Waits => ("#eceff1", "#78838c"),
            Self::OnHold => ("#e5dbff", "#7048e8"),
            Self::Failed => ("#ffc9c9", "#c92a2a"),
            Self::Done => ("#d3f9d8", "#2b8a3e"),
        }
    }
}

impl Drawing {
    pub fn new(known: Known<'_>, options: Options) -> Self {
        let graph = &known.plan.graph;
        let queue = Queue::new(known);
        let node = |task: &Task| {
            let mut states = known.plan.states.iter();
            let now = states.find(|now| now.task == task.id)?;
            let is_shown = options.has_finished || now.progress != Progress::Satisfied;
            is_shown.then(|| {
                let state = state::of_task(known, &queue, task, now);
                Node::new(task, &state)
            })
        };
        let mut boxes: Vec<_> = graph
            .milestones
            .iter()
            .map(|milestone| MilestoneBox {
                id: milestone.id,
                title: printable(&milestone.title, TEXT),
                nodes: Vec::new(),
            })
            .collect();
        let mut outside = Vec::new();
        let mut shown = Vec::new();
        for task in &graph.tasks {
            let Some(node) = node(task) else {
                continue;
            };
            shown.push(task);
            let milestone = task.milestone.filter(|_| !options.is_flat);
            let around = boxes.iter_mut().find(|one| Some(one.id) == milestone);
            around
                .map_or(&mut outside, |around| &mut around.nodes)
                .push(node);
        }
        boxes.retain(|one| !one.nodes.is_empty());
        let is_shown = |id: &TaskId| shown.iter().any(|task| task.id == *id);
        let arrows = shown.iter().flat_map(|task| {
            let needs = task.depends_on.iter().filter(|id| is_shown(id));
            needs.map(|need| (*need, task.id))
        });
        Self {
            arrows: arrows.collect(),
            boxes,
            outside,
        }
    }

    /// The text for D2.
    pub fn d2(&self) -> String {
        let mut text = String::from("direction: right\n");
        let looks = Look::ALL.into_iter();
        let looks: Vec<_> = looks
            .filter(|look| self.nodes().any(|node| node.look == *look))
            .collect();
        if !looks.is_empty() {
            text += "classes: {\n";
            for look in looks {
                let (fill, border) = look.colors();
                push_class(&mut text, look.name(), fill, border);
            }
            if !self.boxes.is_empty() {
                push_class(&mut text, "milestone", BOX_FILL, BOX_BORDER);
            }
            text += "}\n";
        }
        let push_node = |text: &mut String, indent: &str, node: &Node| {
            let (id, look) = (node.id.0, node.look.name());
            let label = in_d2(&node.lines);
            push(
                text,
                format_args!("{indent}t{id}: {label} {{class: {look}}}"),
            );
        };
        // An arrow has to name a task inside a box by its full path.
        let mut paths = BTreeMap::new();
        for around in &self.boxes {
            let id = around.id.0;
            let label = in_d2(std::slice::from_ref(&around.title));
            push(&mut text, format_args!("m{id}: {label} {{"));
            text += "  class: milestone\n";
            for node in &around.nodes {
                push_node(&mut text, "  ", node);
                paths.insert(node.id, format!("m{id}.t{}", node.id.0));
            }
            text += "}\n";
        }
        for node in &self.outside {
            push_node(&mut text, "", node);
            paths.insert(node.id, format!("t{}", node.id.0));
        }
        for (from, to) in &self.arrows {
            push(&mut text, format_args!("{} -> {}", paths[from], paths[to]));
        }
        text
    }

    /// The text for Graphviz.
    pub fn dot(&self) -> String {
        let mut text = String::from("digraph plan {\n  rankdir=LR\n");
        push(
            &mut text,
            format_args!(
                "  node [shape=box, style=\"rounded,filled\", fontname=\"Helvetica\", \
                 fontcolor=\"{TEXT_COLOR}\"]"
            ),
        );
        let push_node = |text: &mut String, indent: &str, node: &Node| {
            let (fill, border) = node.look.colors();
            let (id, label) = (node.id.0, in_dot(&node.lines));
            push(
                text,
                format_args!(
                    "{indent}t{id} [label={label}, fillcolor=\"{fill}\", color=\"{border}\"]"
                ),
            );
        };
        for around in &self.boxes {
            let label = in_dot(std::slice::from_ref(&around.title));
            // Graphviz only draws a box if the name starts like this.
            push(
                &mut text,
                format_args!("  subgraph cluster_m{} {{", around.id.0),
            );
            push(&mut text, format_args!("    label={label}"));
            push(
                &mut text,
                format_args!(
                    "    graph [style=\"rounded,filled\", fillcolor=\"{BOX_FILL}\", \
                     color=\"{BOX_BORDER}\", fontname=\"Helvetica\", fontcolor=\"{TEXT_COLOR}\"]"
                ),
            );
            for node in &around.nodes {
                push_node(&mut text, "    ", node);
            }
            text += "  }\n";
        }
        for node in &self.outside {
            push_node(&mut text, "  ", node);
        }
        for (from, to) in &self.arrows {
            push(&mut text, format_args!("  t{} -> t{}", from.0, to.0));
        }
        text + "}\n"
    }

    fn nodes(&self) -> impl Iterator<Item = &Node> {
        let inside = self.boxes.iter().flat_map(|one| &one.nodes);
        inside.chain(&self.outside)
    }
}

impl Node {
    fn new(task: &Task, state: &State) -> Self {
        let title = format!("{} {}", task.id.0, printable(&task.title, TEXT));
        let mut lines = wrapped(&title);
        lines.extend(wrapped(&printable(&state.words(), TEXT)));
        Self {
            id: task.id,
            lines,
            look: Look::of(state),
        }
    }
}

fn push(text: &mut String, line: std::fmt::Arguments<'_>) {
    // Writing into a string cannot fail.
    let _ = writeln!(text, "{line}");
}

fn push_class(text: &mut String, name: &str, fill: &str, border: &str) {
    push(
        text,
        format_args!(
            "  {name}: {{style: {{fill: \"{fill}\"; stroke: \"{border}\"; font-color: \
             \"{TEXT_COLOR}\"; border-radius: 6}}}}"
        ),
    );
}

/// The text in lines that break between words. A longer word has a line of its own.
fn wrapped(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split(' ') {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= LINE => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.into()),
        }
    }
    lines
}

/// `$` would start a substitution, also between quotes.
fn in_d2(lines: &[String]) -> String {
    quoted(lines, &[('\\', "\\\\"), ('"', "\\\""), ('$', "\\$")])
}

/// Graphviz reads names of characters, such as `&lt;`, in every label.
fn in_dot(lines: &[String]) -> String {
    quoted(lines, &[('\\', "\\\\"), ('"', "\\\""), ('&', "&amp;")])
}

fn quoted(lines: &[String], escapes: &[(char, &str)]) -> String {
    let mut text = String::from("\"");
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            text += "\\n";
        }
        for character in line.chars() {
            match escapes.iter().find(|(from, _)| *from == character) {
                Some((_, to)) => text += to,
                None => text.push(character),
            }
        }
    }
    text + "\""
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assignment::AssignmentState;
    use crate::graph::{Milestone, Readiness};
    use crate::known::tests::{Kept, assignment, planned};

    /// Task 1 is done, 2 needs it and is being worked on, 3 in the other milestone needs 2, and 4
    /// without a milestone needs 1 and 3. The last milestone has no task.
    fn plan() -> Kept {
        let mut kept = planned(&[&[], &[1], &[2], &[1, 3]]);
        let milestone = |(id, title): (i64, &str)| Milestone {
            id: MilestoneId(id),
            title: title.into(),
            goal: "Not shown".into(),
        };
        let milestones = [(1, "First"), (2, "Second"), (3, "Empty")];
        kept.plan.graph.milestones = milestones.map(milestone).into();
        for (task, milestone) in [(0, 1), (1, 1), (2, 2)] {
            kept.plan.graph.tasks[task].milestone = Some(MilestoneId(milestone));
        }
        kept.plan.states[0].progress = Progress::Satisfied;
        let work = assignment(11, AssignmentState::Running);
        kept.plan.states[1].progress = Progress::Assigned;
        kept.plan.states[1].assignment = Some(work.id);
        kept.assignments = vec![work];
        kept
    }

    fn drawn(kept: &Kept, is_flat: bool, has_finished: bool) -> [String; 2] {
        let options = Options {
            is_flat,
            has_finished,
        };
        let drawing = Drawing::new(kept.known(), options);
        [drawing.d2(), drawing.dot()]
    }

    #[test]
    fn both_formats_show_open_tasks_in_the_boxes_of_their_milestones() {
        let [d2, dot] = drawn(&plan(), false, false);
        let expected = r##"direction: right
classes: {
  working: {style: {fill: "#cfe8ff"; stroke: "#1971c2"; font-color: "#1a1a1a"; border-radius: 6}}
  waits: {style: {fill: "#eceff1"; stroke: "#78838c"; font-color: "#1a1a1a"; border-radius: 6}}
  milestone: {style: {fill: "#fafafa"; stroke: "#adb5bd"; font-color: "#1a1a1a"; border-radius: 6}}
}
m1: "First" {
  class: milestone
  t2: "2 Task 2\nworking" {class: working}
}
m2: "Second" {
  class: milestone
  t3: "3 Task 3\nafter 2" {class: waits}
}
t4: "4 Task 4\nafter 3" {class: waits}
m1.t2 -> m2.t3
m2.t3 -> t4
"##;
        assert_eq!(d2, expected);
        let expected = r##"digraph plan {
  rankdir=LR
  node [shape=box, style="rounded,filled", fontname="Helvetica", fontcolor="#1a1a1a"]
  subgraph cluster_m1 {
    label="First"
    graph [style="rounded,filled", fillcolor="#fafafa", color="#adb5bd", fontname="Helvetica", fontcolor="#1a1a1a"]
    t2 [label="2 Task 2\nworking", fillcolor="#cfe8ff", color="#1971c2"]
  }
  subgraph cluster_m2 {
    label="Second"
    graph [style="rounded,filled", fillcolor="#fafafa", color="#adb5bd", fontname="Helvetica", fontcolor="#1a1a1a"]
    t3 [label="3 Task 3\nafter 2", fillcolor="#eceff1", color="#78838c"]
  }
  t4 [label="4 Task 4\nafter 3", fillcolor="#eceff1", color="#78838c"]
  t2 -> t3
  t3 -> t4
}
"##;
        assert_eq!(dot, expected);
    }

    #[test]
    fn boxes_can_be_left_out_and_finished_tasks_added() {
        let [d2, dot] = drawn(&plan(), true, true);
        for text in [&d2, &dot] {
            assert!(!text.contains("First") && !text.contains("cluster"));
            assert!(text.contains(r#""1 Task 1\ndone""#));
            let arrows = text.lines().filter(|line| line.contains("->"));
            let arrows: Vec<_> = arrows.map(str::trim).collect();
            assert_eq!(arrows, ["t1 -> t2", "t2 -> t3", "t1 -> t4", "t3 -> t4"]);
        }
        let [d2, dot] = drawn(&plan(), false, true);
        assert!(d2.contains("m1.t1 -> m1.t2\n") && d2.contains("m1.t1 -> t4\n"));
        assert!(dot.contains("    t1 [label="));
        assert!(![d2, dot].iter().any(|text| text.contains("Empty")));
    }

    #[test]
    fn an_empty_plan_is_an_empty_graph() {
        let [d2, dot] = drawn(&planned(&[]), false, false);
        assert_eq!(d2, "direction: right\n");
        assert!(dot.starts_with("digraph plan {\n") && dot.ends_with("]\n}\n"));
    }

    #[test]
    fn texts_can_contain_anything() {
        let mut kept = planned(&[&[]]);
        let task = &mut kept.plan.graph.tasks[0];
        task.title = "\"a\" \\n\r\n${b} {c} |d| #e &lt; \\".into();
        task.milestone = Some(MilestoneId(1));
        task.on_hold = Some("until\n\"$\"".into());
        kept.plan.states[0].readiness = Readiness::OnHold;
        kept.plan.graph.milestones = vec![Milestone {
            id: MilestoneId(1),
            title: "$ \"\\".into(),
            goal: String::new(),
        }];
        let [d2, dot] = drawn(&kept, false, false);
        let label = r#""1 \"a\" \\n \${b} {c} |d| #e &lt; \\\non hold: until \"\$\"""#;
        assert!(d2.contains(&format!("t1: {label} {{class: on-hold}}")));
        assert!(d2.contains(r#"m1: "\$ \"\\" {"#));
        let label = r#""1 \"a\" \\n ${b} {c} |d| #e &amp;lt; \\\non hold: until \"$\"""#;
        assert!(dot.contains(&format!("t1 [label={label}, ")));
        assert!(dot.contains(r#"label="$ \"\\""#));
    }
}

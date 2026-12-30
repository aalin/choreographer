//! Counting the tokens that an agent reports in the output of a run, while it is written or later.

use crate::Result;
use crate::agent::{AgentEvent, Reader};
use crate::server::Server;
use crate::store::RunId;
use crate::supervise::OUTPUT;
use choreographer_core::usage::Tokens;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader, ErrorKind};
use std::path::Path;
use tracing::{info, warn};

/// Tokens for each model. The name is empty if the agent does not say it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PerModel(pub BTreeMap<String, Tokens>);

impl PerModel {
    /// Nothing is kept for a model that used no tokens.
    pub fn add(&mut self, model: &str, tokens: Tokens) {
        if !tokens.is_empty() {
            let sum = self.0.entry(model.to_owned()).or_default();
            *sum = sum.with(tokens, u64::saturating_add);
        }
    }

    pub fn add_all(&mut self, other: &Self) {
        for (model, tokens) in &other.0 {
            self.add(model, *tokens);
        }
    }

    /// What is left without `other`, and never less than nothing.
    pub fn without(&self, other: &Self) -> Self {
        let mut left = Self::default();
        for (model, tokens) in &self.0 {
            left.add(model, tokens.with(other.of(model), u64::saturating_sub));
        }
        left
    }

    /// Whether nothing in `earlier` is larger than here.
    pub fn continues(&self, earlier: &Self) -> bool {
        earlier.without(self).is_empty()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// What all models read together.
    pub fn all_input(&self) -> u64 {
        let inputs = self.0.values().map(|tokens| tokens.all_input());
        inputs.fold(0, u64::saturating_add)
    }

    fn of(&self, model: &str) -> Tokens {
        self.0.get(model).copied().unwrap_or_default()
    }
}

/// What the output of one run says about its tokens.
#[derive(Debug, Default)]
pub struct Counted {
    /// The last report about the whole session so far.
    pub session: PerModel,
    /// The steps of this run that the report includes.
    pub before: PerModel,
    /// The steps since then, by the ID of their message.
    open: HashMap<String, (String, Tokens)>,
    /// The messages in `before`.
    known: HashSet<String>,
    /// The messages of the main agent.
    steps: HashSet<String>,
    pub largest_context: Option<u64>,
}

impl Counted {
    pub fn add(&mut self, event: &AgentEvent) {
        match event {
            AgentEvent::ContextSize(size) => {
                self.largest_context = self.largest_context.max(Some(*size));
            }
            AgentEvent::Step(message) => {
                self.steps.insert(message.clone());
            }
            AgentEvent::StepTokens {
                message,
                model,
                tokens,
            } if !self.known.contains(message) => {
                let step = self.open.entry(message.clone()).or_default();
                *step = (model.clone(), step.1.with(*tokens, u64::max));
            }
            // A smaller sum means that the agent does not know it.
            AgentEvent::SessionTokens(session) if session.continues(&self.session) => {
                self.session = session.clone();
                self.before.add_all(&self.after());
                self.known.extend(self.open.drain().map(|(id, _)| id));
            }
            _ => {}
        }
    }

    /// The steps that no report includes.
    pub fn after(&self) -> PerModel {
        let mut after = PerModel::default();
        for (model, tokens) in self.open.values() {
            after.add(model, *tokens);
        }
        after
    }

    /// How often the main agent called the model, if the output says it.
    pub fn steps(&self) -> Option<u64> {
        (!self.steps.is_empty()).then_some(self.steps.len() as u64)
    }

    fn is_empty(&self) -> bool {
        self.session.is_empty() && self.open.is_empty()
    }
}

/// Reads a saved output line by line, because it can be large.
fn read(file: &Path, run: RunId) -> std::io::Result<Counted> {
    let mut output = BufReader::new(File::open(file)?);
    let (mut reader, mut counted) = (Reader::new(run.0), Counted::default());
    let mut line = Vec::new();
    while output.read_until(b'\n', &mut line)? > 0 {
        for event in reader.read(&String::from_utf8_lossy(&line), None) {
            counted.add(&event);
        }
        line.clear();
    }
    Ok(counted)
}

impl Server {
    /// Fills in the tokens and steps of runs that ended before they were counted, or whose daemon
    /// crashed. Tokens that are already stored stay as they are.
    /// Each run is stored on its own, so this can go on after an interruption.
    pub(crate) fn count_earlier_runs(&self) {
        match self.count_earlier() {
            Ok((0, 0)) => {}
            Ok((filled, unknown)) => info!(filled, unknown, "counted the tokens of earlier runs"),
            Err(error) => warn!(%error, "could not count the tokens of earlier runs"),
        }
    }

    /// Returns how many runs have tokens now, and of how many nothing is known.
    fn count_earlier(&self) -> Result<(usize, usize)> {
        let runs = self.state().store.uncounted_runs()?;
        let (mut filled, mut unknown) = (0, 0);
        for (run, has_tokens) in runs {
            let file = self.paths.runs().join(run.0.to_string()).join(OUTPUT);
            // Nobody has to wait for this, because the state is not locked meanwhile.
            let counted = read(&file, run).unwrap_or_else(|error| {
                if error.kind() != ErrorKind::NotFound {
                    warn!(%error, run = run.0, "could not read the output of an earlier run");
                }
                Counted::default()
            });
            if has_tokens {
                self.state().store.set_steps(run, counted.steps())?;
                continue;
            }
            self.state().store.set_tokens(run, &counted)?;
            if counted.is_empty() {
                unknown += 1;
            } else {
                filled += 1;
            }
        }
        Ok((filled, unknown))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::tests::state;
    use choreographer_core::assignment::{AssignmentId, RunEnd};
    use choreographer_core::project::ProjectId;
    use choreographer_core::protocol::Speaker;
    use choreographer_core::usage::{Purpose, RunKind, RunTokens, TokenRun};
    use std::fs;
    use std::sync::{Arc, Mutex, mpsc};

    /// Input, written to the cache, read from it, and output.
    type Numbers = [u64; 4];

    /// The end of a turn of Claude, with the sums of the session.
    fn result(models: &[(&str, Numbers)]) -> String {
        let models = models.iter().map(|(model, [input, write, read, output])| {
            format!(
                r#""{model}":{{"inputTokens":{input},"cacheCreationInputTokens":{write},"cacheReadInputTokens":{read},"outputTokens":{output},"thinkingTokens":1}}"#
            )
        });
        let models = models.collect::<Vec<_>>().join(",");
        format!(
            r#"{{"type":"result","subtype":"success","is_error":false,"usage":{{"output_tokens":9999}},"modelUsage":{{{models}}}}}"#
        )
    }

    fn step(id: &str, parent: Option<&str>, model: &str, numbers: Numbers) -> String {
        let [input, write, read, output] = numbers;
        let parent = parent.map_or("null".into(), |parent| format!("\"{parent}\""));
        format!(
            r#"{{"type":"assistant","message":{{"id":"{id}","model":"{model}","content":[],"usage":{{"input_tokens":{input},"cache_creation_input_tokens":{write},"cache_read_input_tokens":{read},"output_tokens":{output}}}}},"parent_tool_use_id":{parent}}}"#
        )
    }

    fn codex(input: u64, cached: u64, written: u64, output: u64) -> String {
        format!(
            r#"{{"type":"turn.completed","usage":{{"input_tokens":{input},"cached_input_tokens":{cached},"cache_write_input_tokens":{written},"output_tokens":{output},"reasoning_output_tokens":1}}}}"#
        )
    }

    struct Runs {
        _temp: tempfile::TempDir,
        server: Server,
        project: ProjectId,
        work: AssignmentId,
    }

    impl Runs {
        fn new() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let (paths, mut state) = state(temp.path());
            let project = state.store.project_at(Path::new("/project")).unwrap().id;
            state.store.say(project, Speaker::User, "Hello").unwrap();
            let work = state
                .store
                .add_task(project, "Task", "", Default::default())
                .unwrap();
            let server = Server {
                state: Arc::new(Mutex::new(state)),
                paths: Arc::new(paths),
                stop: mpsc::channel().0,
            };
            Self {
                _temp: temp,
                server,
                project,
                work,
            }
        }

        /// Adds a run that has ended, with its output but without its tokens.
        fn add(&self, session: &str, output: Option<&[u8]>) -> RunId {
            let store = &mut self.server.state().store;
            let run = store.start_run(self.work, RunKind::Work).unwrap();
            store.set_run_session(run, Some(session)).unwrap();
            let end = RunEnd::Interrupted;
            store.end_run(run, &end, None, None).unwrap();
            if let Some(output) = output {
                let directory = self.server.paths.runs().join(run.0.to_string());
                fs::create_dir_all(&directory).unwrap();
                fs::write(directory.join(OUTPUT), output).unwrap();
            }
            run
        }

        fn all(&self) -> Vec<TokenRun> {
            self.server.state().store.token_runs(self.project).unwrap()
        }

        fn shown(&self) -> Vec<String> {
            self.all().iter().map(shown).collect()
        }
    }

    fn shown(run: &TokenRun) -> String {
        let RunTokens::Known {
            models,
            is_incomplete,
        } = &run.tokens
        else {
            return format!("{:?}", run.tokens);
        };
        let models = models.iter().map(|one| {
            let t = one.tokens;
            let name = one.model.as_deref().unwrap_or("?");
            let numbers = [t.input, t.cache_write, t.cache_read, t.output];
            format!("{name} {numbers:?}")
        });
        let mark = if *is_incomplete { "+" } else { "" };
        models.collect::<Vec<_>>().join(", ") + mark
    }

    /// What is found in the outputs of some runs, which are given with their session.
    fn count(runs: &[(&str, Vec<String>)]) -> Vec<String> {
        let all = Runs::new();
        for (session, lines) in runs {
            all.add(session, Some(lines.join("\n").as_bytes()));
        }
        all.server.count_earlier().unwrap();
        all.shown()
    }

    #[test]
    fn a_run_has_what_it_added_to_the_sums_of_its_session() {
        let first = result(&[("a[1m]", [10, 100, 1000, 40])]);
        let second = result(&[("a[1m]", [12, 150, 3000, 45]), ("b", [1, 0, 0, 2])]);
        let shown = count(&[
            ("one", vec![first.clone()]),
            // The empty turn repeats the sums of the run before.
            ("one", vec![first, second]),
            ("two", vec![result(&[("a", [5, 0, 0, 5])])]),
            // It counts from zero again.
            ("one", vec![result(&[("a", [3, 200, 100, 7])])]),
            ("one", vec![result(&[("a", [4, 200, 300, 9])])]),
        ]);
        let expected = [
            "a [10, 100, 1000, 40]",
            "a [2, 50, 2000, 5], b [1, 0, 0, 2]",
            "a [5, 0, 0, 5]",
            "a [3, 200, 100, 7]",
            "a [1, 0, 200, 2]",
        ];
        assert_eq!(shown, expected);
    }

    #[test]
    fn what_was_cut_off_is_not_counted_twice() {
        let start = result(&[("a", [10, 100, 1000, 40])]);
        let cut_off = step("m1", None, "a", [2, 50, 1000, 3]);
        let last = step("m2", None, "a", [1, 20, 1100, 1]);
        let run = |sums| {
            count(&[
                ("s", vec![start.clone()]),
                ("s", vec![cut_off.clone()]),
                ("s", vec![last.clone(), result(&[("a", sums)])]),
            ])
        };
        let shown = run([13, 170, 3100, 60]);
        let expected = [
            "a [10, 100, 1000, 40]",
            "a [2, 50, 1000, 3]+",
            "a [1, 20, 1100, 17]",
        ];
        assert_eq!(shown, expected, "the sums include it");
        let shown = run([11, 120, 2100, 50]);
        assert_eq!(shown[1], expected[1]);
        assert_eq!(shown[2], "a [1, 20, 1100, 10]", "the agent has lost it");
    }

    #[test]
    fn steps_count_once_and_subagents_belong_to_the_run() {
        let lines = [
            step("m1", None, "a", [2, 50, 1000, 3]),
            step("m1", None, "a", [2, 50, 1000, 3]),
            step("m2", Some("toolu_1"), "b", [9000, 0, 0, 1]),
            result(&[("a", [2, 50, 1000, 30]), ("b", [9000, 0, 0, 10])]),
            // A repeated step is already in the sums.
            step("m1", None, "a", [2, 50, 1000, 3]),
            step("m3", None, "a", [1, 10, 1050, 4]),
        ];
        let runs = Runs::new();
        runs.add("s", Some(lines.join("\n").as_bytes()));
        runs.server.count_earlier().unwrap();
        assert_eq!(runs.shown(), ["a [3, 60, 2050, 34], b [9000, 0, 0, 10]+"]);
        assert_eq!(runs.all()[0].largest_context, Some(1061));
    }

    #[test]
    fn steps_are_the_messages_of_the_main_agent() {
        let numbers = [2, 50, 1000, 3];
        let synthetic = step("m9", None, "<synthetic>", [0; 4]);
        let lines = [
            step("m1", None, "a", numbers),
            step("m1", None, "a", numbers),
            step("m2", Some("toolu_1"), "b", numbers),
            step("m3", None, "a", numbers),
            synthetic,
            result(&[("a", [4, 100, 2000, 30])]),
        ];
        let runs = Runs::new();
        let output = lines.join("\n");
        let first = runs.add("one", Some(output.as_bytes()));
        runs.add("two", Some(codex(100, 40, 50, 10).as_bytes()));
        runs.server.count_earlier().unwrap();
        let steps = |runs: &Runs| runs.all().iter().map(|run| run.steps).collect::<Vec<_>>();
        assert_eq!(steps(&runs), [Some(2), None]);

        // Its tokens were stored before steps were counted, and differ from the output now.
        let shown = |runs: &Runs| runs.shown()[0].clone();
        runs.server.state().store.before_steps(first, 77);
        let before = shown(&runs);
        assert!(before.contains("77"), "{before}");
        runs.server.count_earlier().unwrap();
        assert_eq!(steps(&runs), [Some(2), None]);
        assert_eq!(shown(&runs), before);
        assert!(
            runs.server
                .state()
                .store
                .uncounted_runs()
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn codex_counts_cached_input_as_input() {
        let shown = count(&[
            ("s", vec![codex(100, 40, 50, 10)]),
            ("s", vec![r#"{"type":"turn.failed"}"#.into()]),
            // The model was not asked.
            ("s", vec![codex(0, 0, 0, 0)]),
            ("s", vec![codex(300, 200, 60, 25)]),
        ]);
        let expected = ["? [10, 50, 40, 10]", "Unknown", "Unknown"];
        assert_eq!(shown[..3], expected);
        assert_eq!(shown[3], "? [30, 10, 160, 15]");
    }

    #[test]
    fn earlier_runs_are_filled_in_once() {
        let runs = Runs::new();
        let output = result(&[("a", [1, 2, 3, 4])]);
        let first = runs.add("one", Some(output.as_bytes()));
        runs.add("two", None);
        runs.add("three", Some(b"\xff\x00{\"type\":\"resu"));
        // An interrupted search goes on with the rest.
        let file = runs.server.paths.runs().join(first.0.to_string());
        let counted = read(&file.join(OUTPUT), first).unwrap();
        let stored = runs.server.state().store.set_tokens(first, &counted);
        stored.unwrap();
        runs.add("four", Some(output.as_bytes()));
        assert_eq!(runs.server.count_earlier().unwrap(), (1, 2));
        let expected = ["a [1, 2, 3, 4]", "Unknown", "Unknown", "a [1, 2, 3, 4]"];
        assert_eq!(runs.shown(), expected);
        assert_eq!(runs.server.count_earlier().unwrap(), (0, 0));
        assert_eq!(runs.shown(), expected);
    }

    #[test]
    fn runs_say_what_they_were_for_also_after_cancelled_work() {
        let runs = Runs::new();
        runs.add("s", None);
        let task = {
            let store = &mut runs.server.state().store;
            let task = store.assignment(runs.work).unwrap().tasks[0].id;
            store.cancel(runs.work).unwrap();
            let again = store
                .assign(runs.project, task, Default::default(), None)
                .unwrap();
            let run = store.start_run(again, RunKind::Merge).unwrap();
            store.end_run(run, &RunEnd::Merged, None, None).unwrap();
            store.start_run(again, RunKind::Review).unwrap();
            store.start_handover(runs.project).unwrap();
            task
        };
        let all = runs.all();
        let task = vec![task];
        let about = all.iter().map(|run| (run.purpose, run.tasks.clone()));
        let about: Vec<_> = about.collect();
        let expected = [
            (Purpose::Work, task.clone()),
            (Purpose::Merge, task.clone()),
            (Purpose::Review, task),
            (Purpose::Handover, Vec::new()),
        ];
        assert_eq!(about, expected);
        assert_eq!(all[1].tokens, RunTokens::NoAgent);
        assert_eq!(all[2].tokens, RunTokens::Running);
        let other = runs.server.state().store.project_at(Path::new("/other"));
        let other = other.unwrap().id;
        let others = runs.server.state().store.token_runs(other).unwrap();
        assert!(others.is_empty());
    }
}

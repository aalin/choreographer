//! What agents can read about the settings that apply to a project now: each value with its
//! source, what follows for each role, and what is wrong with the files.

use crate::agent::{Agent, Role};
use crate::config::{ForRole, GlobalConfig, Keys, LastValid, PROJECT_FILE, ProjectConfig, Roles};
use crate::server::State;
use crate::store::StoredProject;
use crate::{Error, Result};
use choreographer_core::project::ProjectId;
use serde::Serialize;
use serde_json::{Map, Value};
use std::path::Path;

const USER_FILE: &str = "config.toml";

/// What can run code, and needs the trust of the user. See [`ProjectConfig::commands`].
const COMMANDS: [&str; 4] = [
    "workspace.env",
    "workspace.setup",
    "checks.commands",
    "generated.command",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum File {
    Project,
    User,
}

impl State {
    pub(crate) fn read_settings(&self, project: ProjectId) -> Result<String> {
        let project = self.store.project(project)?;
        let own = self.settings_in_use(&project);
        Ok(describe(&project, own, self.paths.config(), &self.global))
    }
}

/// `own` are the settings of the project, or why there are none.
fn describe(
    project: &StoredProject,
    own: Result<LastValid<ProjectConfig>>,
    user_file: &Path,
    user: &LastValid<GlobalConfig>,
) -> String {
    let mut lines = vec![
        "The settings of Choreographer that apply to this project now. Work that runs already \
         keeps those it started with. A name such as checks.commands means commands under \
         [checks]."
            .to_owned(),
    ];

    lines.push(heading(&project.path.join(PROJECT_FILE)));
    match &own {
        Ok(own) => {
            if let Some(mistake) = &own.mistake {
                lines.push(format!(
                    "MISTAKE in the file: {}\nAll values of it below are the last valid ones. \
                     Until it is corrected, no permission under [mcp] counts.",
                    without_excerpt(mistake)
                ));
            }
            let is_untrusted = !own.config.untrusted(&project.trusted_commands).is_empty();
            if is_untrusted {
                lines.push(
                    "The user has not trusted the commands marked NOT TRUSTED yet. No work on \
                     tasks starts until they allow them with t in the TUI."
                        .into(),
                );
            }
            list(&mut lines, File::Project, own, is_untrusted);
            if !own.config.mcp.requested().is_empty() {
                lines.push(
                    "A permission under mcp counts only after the user has confirmed it with E in \
                     the TUI. Whether they have is not shown here."
                        .into(),
                );
            }
        }
        Err(Error(problem)) => lines.push(format!(
            "PROBLEM: {}\nWithout valid settings, nothing starts in this project until this is \
             corrected. Below are only the settings of the user.",
            without_excerpt(problem)
        )),
    }

    lines.push(heading(user_file));
    if let Some(mistake) = &user.mistake {
        lines.push(format!(
            "MISTAKE in the file: {}\nAll values of it below are the last valid ones.",
            without_excerpt(mistake)
        ));
    }
    list(&mut lines, File::User, user, false);

    let own = own.ok();
    if let Some(own) = &own {
        lines.push("\n## Where both files count".into());
        lines.extend(both(own, user));
    }
    lines.push(
        "\n## What results for each role\nA [roles] section in choreographer.toml replaces that of \
         config.toml as a whole."
            .into(),
    );
    lines.extend(roles(own.as_ref(), user));
    lines.join("\n")
}

fn heading(file: &Path) -> String {
    let state = match file.exists() {
        true => "exists",
        false => "does not exist",
    };
    format!("\n## {} ({state})", file.display())
}

/// All settings of one file, first those that it sets.
fn list<T: Serialize>(lines: &mut Vec<String>, file: File, valid: &LastValid<T>, untrusted: bool) {
    let (set, others): (Vec<_>, Vec<_>) = settings(&valid.config)
        .into_iter()
        .partition(|(name, _)| valid.keys.has(name));
    let name = file.name();
    if !set.is_empty() {
        lines.push(format!("Source {name}:"));
    }
    for (name, value) in &set {
        let mut line = line(file, name, value, &valid.keys);
        let is_empty = value.as_array().is_some_and(Vec::is_empty)
            || value.as_object().is_some_and(Map::is_empty);
        if untrusted && !is_empty && COMMANDS.contains(&name.as_str()) {
            line += "  # NOT TRUSTED";
        }
        lines.push(line);
    }
    lines.push(format!("Not in {name}, so the default counts:"));
    let others = others.iter();
    lines.extend(others.map(|(name, value)| line(file, name, value, &valid.keys)));
}

/// Every setting with its full name. Serde finds them, so that none can be forgotten.
fn settings<T: Serialize>(config: &T) -> Vec<(String, Value)> {
    fn add(found: &mut Vec<(String, Value)>, name: String, value: Value) {
        // These are one setting each, although they are tables.
        let is_whole = name == "theme" || name == "workspace.env" || name.starts_with("roles.");
        match value {
            Value::Object(table) if !is_whole => {
                for (key, value) in table {
                    let name = match name.is_empty() {
                        true => key,
                        false => format!("{name}.{key}"),
                    };
                    add(found, name, value);
                }
            }
            value => found.push((name, value)),
        }
    }
    let mut found = Vec::new();
    let value = serde_json::to_value(config).expect("settings are valid JSON");
    add(&mut found, String::new(), value);
    found
}

fn line(file: File, name: &str, value: &Value, keys: &Keys) -> String {
    match value {
        Value::Null => {
            let then = file.without(name).unwrap_or("It has no default");
            format!("{name}: not set. {then}")
        }
        // The values can be secrets.
        Value::Object(env) if name == "workspace.env" => {
            let names: Vec<_> = env.keys().map(|name| quoted(name)).collect();
            match names.is_empty() {
                true => format!("{name} = {{}}"),
                false => format!("{name}: {} (values left out)", names.join(", ")),
            }
        }
        Value::Array(commands) if name == "heavy_commands" && !keys.has(name) => format!(
            "{name}: {} common builds and tests, not listed here. A list in the file replaces them \
             all",
            commands.len()
        ),
        // The provider can have been added when the file was read.
        Value::Object(section) if name.starts_with("roles.") => {
            let set = section.iter();
            let set = set.filter(|(key, _)| keys.has(&format!("{name}.{key}")));
            let set = set.map(|(key, value)| (key.clone(), value.clone()));
            format!("{name} = {}", toml(&Value::Object(set.collect())))
        }
        value => format!("{name} = {}", toml(value)),
    }
}

/// The value as it can be written in the file.
fn toml(value: &Value) -> String {
    match value {
        Value::Array(values) => {
            let values: Vec<_> = values.iter().map(toml).collect();
            format!("[{}]", values.join(", "))
        }
        Value::Object(table) => {
            let set = table.iter().filter(|(_, value)| !value.is_null());
            let set: Vec<_> = set.map(|(k, v)| format!("{k} = {}", toml(v))).collect();
            match set.is_empty() {
                true => "{}".into(),
                false => format!("{{ {} }}", set.join(", ")),
            }
        }
        // Texts, numbers and booleans in JSON are the same in TOML.
        value => value.to_string(),
    }
}

fn quoted(text: &str) -> String {
    toml(&text.into())
}

impl File {
    fn name(self) -> &'static str {
        match self {
            Self::Project => PROJECT_FILE,
            Self::User => USER_FILE,
        }
    }

    /// What happens without a setting that has no default.
    fn without(self, name: &str) -> Option<&'static str> {
        Some(match (self, name) {
            (Self::Project, "main_branch") => "It is found out from git",
            (Self::Project, "theme") => "The one in config.toml counts",
            (Self::Project, "generated") => "Agents also resolve conflicts in generated files",
            (Self::Project, "limits.run_minutes") => "A run can take any time",
            (Self::Project, "limits.cost_usd") => "A run can cost any amount",
            (
                Self::Project,
                "roles.planner" | "roles.worker" | "roles.reviewer" | "roles.conflicts"
                | "roles.architect",
            ) => "The section in config.toml counts",
            (Self::User, "theme") => "The theme is \"choreographer\"",
            (Self::User, "claude.model") => "Claude uses its own default",
            (Self::User, "codex.model") => "Codex uses its own setting",
            (Self::User, "roles.planner" | "roles.worker" | "roles.reviewer") => {
                "The general provider and its model count"
            }
            (Self::User, "roles.conflicts") => "The agent of the task resolves conflicts",
            (Self::User, "roles.architect") => "There is no architect",
            _ => return None,
        })
    }
}

fn both(own: &LastValid<ProjectConfig>, user: &LastValid<GlobalConfig>) -> [String; 2] {
    let source = |file: File, keys: &Keys| match keys.has("max_workers") {
        true => file.name(),
        false => "default",
    };
    let (here, all) = (own.config.max_workers, user.config.max_workers);
    let workers = format!(
        "- max_workers: {here} for this project ({}), {all} for all projects together ({}). At \
         most {} apply here.",
        source(File::Project, &own.keys),
        source(File::User, &user.keys),
        here.min(all)
    );
    let text = |theme: &Option<_>| match theme {
        Some(theme) => toml(&serde_json::to_value(theme).expect("a theme is valid JSON")),
        None => "not set".into(),
    };
    let (here, all) = (&own.config.theme, &user.config.theme);
    let (applies, from) = match (here, all) {
        (Some(_), _) => (text(here), PROJECT_FILE),
        (None, Some(_)) => (text(all), USER_FILE),
        (None, None) => (quoted("choreographer"), "default"),
    };
    let theme = format!(
        "- theme: {} in choreographer.toml, {} in config.toml. {applies} applies ({from}), if this \
         theme exists.",
        text(here),
        text(all)
    );
    [workers, theme]
}

fn roles(own: Option<&LastValid<ProjectConfig>>, user: &LastValid<GlobalConfig>) -> Vec<String> {
    let none = Roles::default();
    let sections = own.map_or(&none, |own| &own.config.roles);
    let config = &user.config;
    // Without `..`, so that a new role cannot be forgotten.
    let Roles {
        planner,
        worker,
        reviewer,
        conflicts,
        architect,
    } = sections;
    let agent = |role| Some(config.agent(sections, role, None));
    [
        (
            "planner",
            "also for ideas",
            planner,
            &config.roles.planner,
            agent(Role::Planner),
        ),
        (
            "worker",
            "a model chosen for a task replaces it",
            worker,
            &config.roles.worker,
            agent(Role::Worker),
        ),
        (
            "reviewer",
            "also compares adapted work",
            reviewer,
            &config.roles.reviewer,
            agent(Role::Reviewer),
        ),
        (
            "conflicts",
            "also for tasks with a model of their own",
            conflicts,
            &config.roles.conflicts,
            config.conflicts_agent(sections),
        ),
        (
            "architect",
            "gives advice on plans",
            architect,
            &config.roles.architect,
            config.architect_agent(sections),
        ),
    ]
    .into_iter()
    .map(|(role, about, here, all, agent)| {
        let Some(agent) = agent else {
            let then = File::User.without(&format!("roles.{role}"));
            return format!("- {role}: no section. {}.", then.unwrap_or_default());
        };
        let decides = match (here, own, all) {
            (Some(section), Some(own), _) => Some((File::Project, section, &own.keys)),
            (_, _, Some(section)) => Some((File::User, section, &user.keys)),
            _ => None,
        };
        let result = result(role, &agent, decides, user);
        format!("- {role} ({about}): {result}")
    })
    .collect()
}

/// Provider, model and effort of a role, each with its source. `decides` is the section that counts.
fn result(
    role: &str,
    agent: &Agent,
    decides: Option<(File, &ForRole, &Keys)>,
    user: &LastValid<GlobalConfig>,
) -> String {
    let section = decides.map(|(file, ..)| format!("[roles.{role}] in {}", file.name()));
    let section = section.as_deref().unwrap_or("no section");
    let provider = agent.provider;
    let names_provider =
        decides.is_some_and(|(_, _, keys)| keys.has(&format!("roles.{role}.provider")));
    let from = if names_provider {
        section
    } else if provider != user.config.provider {
        "the general provider when choreographer.toml was last valid"
    } else if user.keys.has("provider") {
        "provider in config.toml"
    } else {
        "default"
    };
    let name = provider.name();
    let model = match &agent.model {
        Some(model) => {
            let is_own = decides.is_some_and(|(_, settings, _)| settings.model.is_some());
            let from = match is_own {
                true => section.to_owned(),
                false => format!("{}.model in config.toml", provider.as_str()),
            };
            format!("model {} ({from})", quoted(model))
        }
        None => format!("no model set, so {name} uses its own default"),
    };
    let effort = match agent.effort {
        Some(effort) => format!("effort {} ({section})", effort.as_str()),
        None => format!("no effort set, so {name} uses its own default"),
    };
    format!(
        "decided by {section}. Provider {} ({from}), {model}, {effort}.",
        provider.as_str()
    )
}

/// Leaves out the lines of the file that a message of the parser quotes, because they can have a
/// value of `workspace.env`. The message also has the number of the line.
fn without_excerpt(message: &str) -> String {
    let is_quoted = |line: &&str| {
        let rest = line.trim_start_matches(|c: char| c == ' ' || c.is_ascii_digit());
        rest.starts_with('|')
    };
    let lines: Vec<_> = message.lines().filter(|line| !is_quoted(line)).collect();
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::tests::{state, write_earlier};

    /// Reads the settings after both files were written.
    struct Sample {
        directory: tempfile::TempDir,
        state: State,
        project: ProjectId,
    }

    impl Sample {
        fn new() -> Self {
            let directory = tempfile::tempdir().unwrap();
            let (_, mut state) = state(directory.path());
            let project = state.store.project_at(directory.path()).unwrap().id;
            Self {
                directory,
                state,
                project,
            }
        }

        fn read(&mut self, own: &str, user: &str) -> String {
            write_earlier(&self.directory.path().join(PROJECT_FILE), own);
            let paths = self.state.paths.clone();
            write_earlier(paths.config(), user);
            self.state.reload(&paths);
            self.state.read_settings(self.project).unwrap()
        }
    }

    /// The lines below this one, until the next heading or source.
    fn below<'a>(text: &'a str, start: &str) -> Vec<&'a str> {
        let mut lines = text.lines().skip_while(|line| !line.starts_with(start));
        assert!(lines.next().is_some(), "{start} is missing in {text}");
        let is_end = |line: &&str| {
            line.is_empty() || line.starts_with("Source ") || line.starts_with("Not in ")
        };
        lines.take_while(|line| !is_end(line)).collect()
    }

    #[test]
    fn each_value_has_its_source_also_if_it_equals_the_default() {
        let mut sample = Sample::new();
        // 3 is the default of the project.
        let own = "max_workers = 3\n[checks]\ncommands = [\"make\"]\n\
                   [workspace.env]\nTOKEN = \"secret\"";
        let text = sample.read(own, "max_workers = 2\ntheme = \"nord\"");

        let set = below(&text, "Source choreographer.toml");
        assert!(set.contains(&"max_workers = 3"), "{text}");
        assert!(set.contains(&"checks.commands = [\"make\"]  # NOT TRUSTED"));
        assert!(set.contains(&"workspace.env: \"TOKEN\" (values left out)  # NOT TRUSTED"));
        assert!(!text.contains("secret"));
        let default = below(&text, "Not in choreographer.toml");
        assert!(default.contains(&"limits.idle_minutes = 60.0"), "{text}");
        assert!(!default.contains(&"max_workers = 3"));

        let set = below(&text, "Source config.toml");
        assert_eq!(set, ["max_workers = 2", "theme = \"nord\""]);
        let default = below(&text, "Not in config.toml");
        assert!(default.contains(&"max_idea_messages = 3"), "{text}");
        assert!(!text.contains("cargo nextest"));
        assert!(text.contains("At most 2 apply here"), "{text}");
        assert!(text.contains("\"nord\" applies (config.toml)"), "{text}");
    }

    #[test]
    fn a_role_in_the_project_replaces_that_of_the_user() {
        let mut sample = Sample::new();
        let text = sample.read(
            "[roles.worker]\neffort = \"low\"",
            "[claude]\nmodel = \"general\"\n[roles.worker]\nmodel = \"big\"\n\
             [roles.reviewer]\nprovider = \"codex\"",
        );
        let role = |name: &str| {
            let start = format!("- {name}");
            let line = text.lines().find(|line| line.starts_with(&start));
            line.unwrap().to_owned()
        };
        // The provider was not in the file.
        assert!(
            text.contains("roles.worker = { effort = \"low\" }"),
            "{text}"
        );
        let own = "[roles.worker] in choreographer.toml";
        let expected = format!(
            "decided by {own}. Provider claude (default), model \"general\" (claude.model in \
             config.toml), effort low ({own})."
        );
        assert!(role("worker").ends_with(&expected), "{text}");
        assert!(role("reviewer").contains("Provider codex ([roles.reviewer] in config.toml)"));
        assert!(role("planner").contains("decided by no section"));
        assert!(role("conflicts").contains("The agent of the task resolves conflicts"));
    }

    #[test]
    fn with_a_mistake_values_and_sources_are_the_last_valid_ones() {
        let mut sample = Sample::new();
        let broken = "max_workers = 5\n[workspace.env]\nTOKEN = secret";
        let text = sample.read(broken, "");
        assert!(text.contains("nothing starts"), "{text}");
        assert!(
            text.contains("line 3") && !text.contains("secret"),
            "{text}"
        );
        assert!(!text.contains("Source choreographer.toml"), "{text}");

        sample.read("max_workers = 2", "max_workers = 6");
        let text = sample.read(broken, "max_worker = 1");
        assert!(text.contains("last valid settings stay in use"), "{text}");
        assert_eq!(
            below(&text, "Source choreographer.toml"),
            ["max_workers = 2"]
        );
        assert_eq!(below(&text, "Source config.toml"), ["max_workers = 6"]);
        assert_eq!(text.matches("MISTAKE").count(), 2, "{text}");
    }

    /// A new setting appears by itself, but somebody has to say what happens without it.
    #[test]
    fn no_setting_is_missing() {
        fn check<T: Serialize + serde::de::DeserializeOwned + std::fmt::Debug>(
            file: File,
            config: &T,
        ) {
            let all = settings(config);
            // The parser names all settings that it knows.
            let error = toml::from_str::<T>("unknown = 1").unwrap_err();
            let known = error.message().split_once("expected one of").unwrap().1;
            let known: Vec<_> = known.split('`').skip(1).step_by(2).collect();
            assert!(known.contains(&"max_workers"));
            for name in known {
                let below = format!("{name}.");
                let mut all = all.iter();
                let is_shown = all.any(|(one, _)| one == name || one.starts_with(&below));
                assert!(is_shown, "{name}");
            }
            for (name, value) in &all {
                assert!(!value.is_null() || file.without(name).is_some(), "{name}");
            }
        }
        check(File::Project, &ProjectConfig::default());
        check(File::User, &GlobalConfig::default());
    }
}

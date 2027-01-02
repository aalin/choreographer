//! Settings from `choreographer.toml` in a project and from the user's global file.

use crate::agent::{Agent, Role};
use crate::permissions::{Mcp, Noted, Rules};
use crate::{Error, Result};
use choreographer_core::approach::ApproachSetting;
pub use choreographer_core::model::Provider;
use choreographer_core::model::{Effort, Offered};
use choreographer_core::theme::ThemeSetting;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

pub const PROJECT_FILE: &str = "choreographer.toml";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GlobalConfig {
    /// Workers and reviewers that may run at the same time in all projects together.
    pub max_workers: usize,
    /// No new work starts when less space is free.
    pub min_free_disk_gb: u64,
    /// The build output of a worktree is cleared when it is larger.
    pub max_build_output_gb: u64,
    /// Builds, tests and other heavy commands that may run at the same time in all projects.
    pub max_heavy_commands: usize,
    /// Which commands of workers count as heavy: a program, and arguments that must follow it.
    /// Checks and setup commands always count.
    pub heavy_commands: Vec<String>,
    /// How often connected agents may write in an idea until the user writes or answers there. A
    /// project cannot change it, because an agent could then raise it.
    pub max_idea_messages: usize,
    /// How often connected agents may send the same finished work back until the user decides about
    /// it. A project cannot change it either.
    pub max_change_requests: usize,
    /// The terminal tells the user when something needs them. The daemon passes it on to the TUI.
    pub notifications: bool,
    /// Panes slide in and out, and NEEDS YOU pulses. The daemon passes it on to the TUI.
    pub animations: bool,
    /// The TUI starts with the focus mode, which dims the panes without the focus.
    pub focus_mode: bool,
    /// Which workers show their approach before they change anything: those of tasks that are
    /// marked for it, of all tasks or of none. The user's choice for a single task is stronger.
    pub approach_first: ApproachSetting,
    /// The colors of the clients. Only they know which themes there are.
    pub theme: Option<ThemeSetting>,
    /// Runs every role and offered model that names no other.
    pub provider: Provider,
    pub claude: Claude,
    pub codex: Codex,
    pub roles: Roles,
    /// What the planner and the user can choose for a task instead of the setting for workers.
    pub models: Vec<Model>,
}

/// Common builds and tests. Commands that start servers are missing on purpose, because they would
/// keep their turn.
const HEAVY: [&str; 64] = [
    "cargo build",
    "cargo check",
    "cargo clippy",
    "cargo test",
    "cargo nextest",
    "cargo bench",
    "cargo doc",
    "cargo install",
    "make",
    "gmake",
    "ninja",
    "cmake --build",
    "ctest",
    "bazel build",
    "bazel test",
    "swift build",
    "swift test",
    "xcodebuild",
    "gradle",
    "./gradlew",
    "mvn",
    "./mvnw",
    "go build",
    "go test",
    "go vet",
    "dotnet build",
    "dotnet test",
    "zig build",
    "mix compile",
    "mix test",
    "npm test",
    "npm run build",
    "npm run test",
    "pnpm test",
    "pnpm build",
    "pnpm run build",
    "pnpm run test",
    "yarn test",
    "yarn build",
    "yarn run build",
    "yarn run test",
    "bun test",
    "bun run build",
    "bun run test",
    "npx jest",
    "npx vitest",
    "npx tsc",
    "npx playwright test",
    "tsc",
    "jest",
    "vitest",
    "pytest",
    "python -m pytest",
    "python3 -m pytest",
    "uv run pytest",
    "tox",
    "rspec",
    "bin/rspec",
    "bin/rails test",
    "bundle exec rspec",
    "bundle exec rake",
    "bundle exec rails test",
    "rake test",
    "rake spec",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Claude {
    pub program: String,
    /// For all roles with this provider that have none of their own. Claude's own default if this
    /// is not set.
    pub model: Option<String>,
}

impl Default for Claude {
    fn default() -> Self {
        Self {
            program: "claude".into(),
            model: None,
        }
    }
}

/// The sections `[roles.…]` of either file. Which one counts is decided by [`GlobalConfig::agent`],
/// [`GlobalConfig::conflicts_agent`] and [`GlobalConfig::architect_agent`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Roles {
    pub planner: Option<ForRole>,
    pub worker: Option<ForRole>,
    /// Also for the agent that compares adapted work with what the user approved.
    pub reviewer: Option<ForRole>,
    /// Resolves the conflicts of finished work. The agent of the task does it if this is not set.
    pub conflicts: Option<ForRole>,
    /// Gives advice on plans. There is none if this is not set.
    pub architect: Option<ForRole>,
}

impl Roles {
    /// Finds mistakes that the types do not exclude. `general` is the provider of sections that name
    /// none. If it is unknown, their effort is not checked.
    fn check(&self, general: Option<Provider>) -> std::result::Result<(), String> {
        let is_empty = |role: &Option<ForRole>| *role == Some(ForRole::default());
        if is_empty(&self.conflicts) {
            return Err(
                "[roles.conflicts] is empty. Give it a provider, a model or an effort, or remove it \
                 so that the agent of the task resolves conflicts"
                    .into(),
            );
        }
        if is_empty(&self.architect) {
            return Err(
                "[roles.architect] is empty. Give it a provider, a model or an effort, or remove it \
                 so that there is no architect"
                    .into(),
            );
        }
        for (role, settings) in [
            ("planner", &self.planner),
            ("worker", &self.worker),
            ("reviewer", &self.reviewer),
            ("conflicts", &self.conflicts),
            ("architect", &self.architect),
        ] {
            let Some(settings) = settings else {
                continue;
            };
            if settings.model.as_ref().is_some_and(|m| m.trim().is_empty()) {
                return Err(format!("the model in [roles.{role}] is empty"));
            }
            if let Some(provider) = settings.provider.or(general) {
                check_effort(&format!("[roles.{role}]"), provider, settings.effort)?;
            }
        }
        Ok(())
    }

    /// Names the general provider in the sections that name none.
    fn name_provider(&mut self, general: Provider) {
        let Self {
            planner,
            worker,
            reviewer,
            conflicts,
            architect,
        } = self;
        let all = [planner, worker, reviewer, conflicts, architect];
        for settings in all.into_iter().flatten() {
            settings.provider.get_or_insert(general);
        }
    }
}

/// The settings for one role. Without a value, that of the provider counts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ForRole {
    /// The general one if this is not set.
    pub provider: Option<Provider>,
    pub model: Option<String>,
    pub effort: Option<Effort>,
}

/// An entry in `[[models]]`. Clients get it as [`Offered`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub name: String,
    /// The general one if this is not set.
    pub provider: Option<Provider>,
    pub model: String,
    pub effort: Option<Effort>,
    pub good_for: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Codex {
    pub program: String,
    /// For all roles with this provider that have none of their own. Codex's own setting if this
    /// is not set.
    pub model: Option<String>,
}

impl Default for Codex {
    fn default() -> Self {
        Self {
            program: "codex".into(),
            model: None,
        }
    }
}

impl Default for GlobalConfig {
    fn default() -> Self {
        Self {
            max_workers: 4,
            min_free_disk_gb: 5,
            max_build_output_gb: 10,
            // One build alone can use every processor. With two, a long one does not hold up all
            // others, and most have times when they only link or wait.
            max_heavy_commands: 2,
            heavy_commands: HEAVY.map(str::to_owned).into(),
            max_idea_messages: 3,
            max_change_requests: 3,
            notifications: true,
            animations: true,
            focus_mode: false,
            approach_first: ApproachSetting::default(),
            theme: None,
            provider: Provider::default(),
            claude: Claude::default(),
            codex: Codex::default(),
            roles: Roles::default(),
            models: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProjectConfig {
    pub max_workers: usize,
    /// Found out from git if this is not set.
    pub main_branch: Option<String>,
    /// Counts before the one for all projects.
    pub theme: Option<ThemeSetting>,
    pub workspace: Workspace,
    pub checks: Checks,
    pub generated: Option<Generated>,
    pub review: Review,
    pub commits: Commits,
    pub limits: Limits,
    /// Each section replaces the one of the same role in the user's settings.
    pub roles: Roles,
    /// What connected agents ask for. It says nothing about what they may do.
    pub mcp: Mcp,
}

/// What the messages of the commits that Choreographer makes look like.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Commits {
    pub message: MessageLength,
    /// Ends messages with a line such as `Choreographer-Task: 84`.
    pub task_line: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MessageLength {
    /// Only the title of the task.
    #[default]
    Title,
    /// Also a few sentences that the worker writes for the commit.
    Short,
    /// Also the whole summary of the worker.
    Full,
}

/// When the user has to review work, even if the planner thinks that an agent can do it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Review {
    pub always_human: bool,
    /// Files and directories whose changes the user has to see.
    pub human_paths: Vec<String>,
}

impl Review {
    pub fn needs_human(&self, files: &[String]) -> bool {
        let concerns = |path: &String| files.iter().any(|file| Path::new(file).starts_with(path));
        self.always_human || self.human_paths.iter().any(concerns)
    }
}

/// When a run is stopped. The user can retry it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    /// Minutes without any output from the agent. A long test run counts as no output.
    pub idle_minutes: f64,
    /// Minutes for a whole run.
    pub run_minutes: Option<f64>,
    /// Seconds that an agent may stay open after its last turn, before it is stopped. This is no
    /// failure.
    pub finish_seconds: f64,
    /// Has no effect with Codex, which does not report costs.
    pub cost_usd: Option<f64>,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            idle_minutes: 60.0,
            run_minutes: None,
            finish_seconds: 10.0,
            cost_usd: None,
        }
    }
}

impl Default for ProjectConfig {
    fn default() -> Self {
        Self {
            max_workers: 3,
            main_branch: None,
            theme: None,
            workspace: Workspace::default(),
            checks: Checks::default(),
            generated: None,
            review: Review::default(),
            commits: Commits::default(),
            limits: Limits::default(),
            roles: Roles::default(),
            mcp: Mcp::default(),
        }
    }
}

/// How a worktree is prepared for a worker.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Workspace {
    /// Files that git ignores but workers need, such as `.env`.
    pub copy: Vec<String>,
    /// Directories to clone with copy-on-write, such as `node_modules`.
    pub clone: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub setup: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Checks {
    pub commands: Vec<String>,
}

/// Files in the repository that a command makes from others. Conflicts in them need no agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Generated {
    /// Files and directories.
    pub paths: Vec<String>,
    /// Builds all of them again.
    pub command: String,
}

impl Generated {
    pub fn has(&self, file: &str) -> bool {
        let mut paths = self.normal_paths().into_iter();
        paths.any(|path| Path::new(file).starts_with(path))
    }

    /// Whether there are files, and all of them are generated.
    pub fn has_all(&self, files: &[String]) -> bool {
        !files.is_empty() && files.iter().all(|file| self.has(file))
    }

    /// The paths as git writes them, such as `dist` for `./dist/`.
    pub fn normal_paths(&self) -> Vec<String> {
        let normal = |path: &String| {
            let parts = Path::new(path).components();
            let parts = parts.filter(|part| matches!(part, Component::Normal(_)));
            parts.collect::<PathBuf>().to_string_lossy().into_owned()
        };
        self.paths.iter().map(normal).collect()
    }

    /// Finds mistakes that the types do not exclude.
    fn check(&self) -> std::result::Result<(), String> {
        if self.command.trim().is_empty() {
            return Err("the command in [generated] is empty".into());
        }
        if self.paths.is_empty() {
            return Err("[generated] needs at least one path".into());
        }
        // Everything would count as generated.
        match self.normal_paths().iter().any(String::is_empty) {
            true => Err("a path in [generated] must not be the whole project".into()),
            false => Ok(()),
        }
    }
}

impl GlobalConfig {
    /// Decides what a run of this role uses. `project` are the sections of its project. `chosen` is
    /// the model of its task, which replaces the settings of the role. Only workers get one.
    pub fn agent(&self, project: &Roles, role: Role, chosen: Option<&Offered>) -> Agent {
        if let Some(chosen) = chosen {
            return self.agent_with(chosen.provider, Some(&chosen.model), chosen.effort);
        }
        let settings = self.section(project, |roles| match role {
            Role::Planner | Role::Idea => &roles.planner,
            Role::Worker => &roles.worker,
            Role::Reviewer | Role::Comparer => &roles.reviewer,
            Role::Architect => &roles.architect,
        });
        self.agent_for_role(settings.unwrap_or(&ForRole::default()))
    }

    /// The agent that resolves conflicts, if one of the files chooses one for that.
    pub fn conflicts_agent(&self, project: &Roles) -> Option<Agent> {
        let settings = self.section(project, |roles| &roles.conflicts)?;
        Some(self.agent_for_role(settings))
    }

    /// The architect, if one of the files has one.
    pub fn architect_agent(&self, project: &Roles) -> Option<Agent> {
        let settings = self.section(project, |roles| &roles.architect)?;
        Some(self.agent_for_role(settings))
    }

    /// The section of the project, otherwise that of the user. They are never mixed, because a model
    /// of one provider does not fit the other.
    fn section<'a>(
        &'a self,
        project: &'a Roles,
        of: impl Fn(&'a Roles) -> &'a Option<ForRole>,
    ) -> Option<&'a ForRole> {
        of(project).as_ref().or(of(&self.roles).as_ref())
    }

    fn agent_for_role(&self, settings: &ForRole) -> Agent {
        let provider = settings.provider.unwrap_or(self.provider);
        self.agent_with(provider, settings.model.as_ref(), settings.effort)
    }

    fn agent_with(
        &self,
        provider: Provider,
        model: Option<&String>,
        effort: Option<Effort>,
    ) -> Agent {
        let general = match provider {
            Provider::Claude => &self.claude.model,
            Provider::Codex => &self.codex.model,
        };
        Agent {
            provider,
            program: self.program(provider).to_owned(),
            model: model.or(general.as_ref()).cloned(),
            effort,
            read_only: false,
        }
    }

    pub fn program(&self, provider: Provider) -> &str {
        match provider {
            Provider::Claude => &self.claude.program,
            Provider::Codex => &self.codex.program,
        }
    }

    /// The models that can be chosen for a task now.
    pub fn offered_models(&self) -> Vec<Offered> {
        let models = self.models.iter().cloned();
        models
            .map(|entry| Offered {
                name: entry.name,
                provider: entry.provider.unwrap_or(self.provider),
                model: entry.model,
                effort: entry.effort,
                good_for: entry.good_for,
            })
            .collect()
    }

    pub fn offered_model(&self, name: &str) -> Result<Offered> {
        let models = self.offered_models();
        models
            .iter()
            .find(|offered| offered.name == name)
            .cloned()
            .ok_or_else(|| {
                let names: Vec<_> = models.iter().map(|m| m.name.as_str()).collect();
                Error(match names.is_empty() {
                    true => format!(
                        "there is no model {name:?}, because the user's settings offer none. \
                         Leave it out"
                    ),
                    false => format!(
                        "there is no model {name:?}. The user's settings offer: {}",
                        names.join(", ")
                    ),
                })
            })
    }

    pub fn load(file: &Path) -> Result<Self> {
        Self::load_with_keys(file).map(|loaded| loaded.config)
    }

    pub(crate) fn load_with_keys(file: &Path) -> Result<Loaded<Self>> {
        let text = read_text(file)?;
        let mistake = |message| Error(format!("{}: {message}", file.display()));
        refuse_old_forms(&text).map_err(mistake)?;
        let config: Self = parse(file, &text)?;
        require_workers(file, config.max_workers)?;
        config.roles.check(Some(config.provider)).map_err(mistake)?;
        config.check_models().map_err(mistake)?;
        if config.max_heavy_commands == 0 {
            let message = "max_heavy_commands must be at least 1";
            return Err(Error(format!("{}: {message}", file.display())));
        }
        if config.max_idea_messages == 0 {
            let message = "max_idea_messages must be at least 1";
            return Err(Error(format!("{}: {message}", file.display())));
        }
        if config.max_change_requests == 0 {
            let message = "max_change_requests must be at least 1";
            return Err(Error(format!("{}: {message}", file.display())));
        }
        let keys = Keys::of(&text);
        Ok(Loaded { config, keys })
    }

    /// Like [`Roles::check`], for the models that can be chosen for tasks.
    fn check_models(&self) -> std::result::Result<(), String> {
        for (index, entry) in self.models.iter().enumerate() {
            let name = &entry.name;
            for (key, text) in [
                ("name", name),
                ("model", &entry.model),
                ("good_for", &entry.good_for),
            ] {
                if text.trim().is_empty() || text.contains(char::is_control) {
                    return Err(format!(
                        "{key} of number {} in [[models]] must be a text in one line",
                        index + 1
                    ));
                }
            }
            if name.trim() != name || name == "default" {
                return Err(format!(
                    "{name:?} cannot be a name in [[models]]. \"default\" means the setting for \
                     workers, and spaces around a name are not allowed"
                ));
            }
            if self.models[..index].iter().any(|other| other.name == *name) {
                return Err(format!("[[models]] has the name {name:?} twice"));
            }
            let provider = entry.provider.unwrap_or(self.provider);
            check_effort(&format!("{name:?} in [[models]]"), provider, entry.effort)?;
        }
        Ok(())
    }
}

/// Refuses an effort that belongs to another provider.
fn check_effort(
    place: &str,
    provider: Provider,
    effort: Option<Effort>,
) -> std::result::Result<(), String> {
    let known = provider.efforts();
    let Some(effort) = effort.filter(|effort| !known.contains(effort)) else {
        return Ok(());
    };
    let known: Vec<_> = known.iter().map(|effort| effort.as_str()).collect();
    Err(format!(
        "{place} has effort = \"{}\", which {} does not know. It knows: {}",
        effort.as_str(),
        provider.name(),
        known.join(", ")
    ))
}

/// Names the new place of settings that were part of `[claude]`.
fn refuse_old_forms(text: &str) -> std::result::Result<(), String> {
    // Whoever parses the text next reports its mistakes.
    let table: toml::Table = toml::from_str(text).unwrap_or_default();
    let Some(claude) = table.get("claude") else {
        return Ok(());
    };
    let moved: Vec<_> = [
        ("planner", "[claude.planner] is now [roles.planner]"),
        ("worker", "[claude.worker] is now [roles.worker]"),
        ("reviewer", "[claude.reviewer] is now [roles.reviewer]"),
        ("models", "[[claude.models]] is now [[models]]"),
    ]
    .into_iter()
    .filter(|(key, _)| claude.get(key).is_some())
    .map(|(_, message)| message)
    .collect();
    match moved.is_empty() {
        true => Ok(()),
        false => Err(moved.join(", ")),
    }
}

impl ProjectConfig {
    /// Reads the settings from the user's own checkout. Never pass a worker's worktree:
    /// a worker could then change the commands that the daemon runs. The daemon itself uses
    /// [`ProjectConfigs`].
    pub fn load(project: &Path) -> Result<Self> {
        Self::load_with_keys(project).map(|loaded| loaded.config)
    }

    fn load_with_keys(project: &Path) -> Result<Loaded<Self>> {
        let file = project.join(PROJECT_FILE);
        let text = read_text(&file)?;
        let config: Self = parse(&file, &text)?;
        require_workers(&file, config.max_workers)?;
        let generated = config.generated.iter().flat_map(|made| &made.paths);
        let workspace = config.workspace.copy.iter().chain(&config.workspace.clone);
        for path in workspace.chain(generated) {
            let inside = Path::new(path)
                .components()
                .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
            if path.is_empty() || !inside {
                return Err(Error(format!(
                    "{}: \"{path}\" must be a relative path inside the project",
                    file.display()
                )));
            }
        }
        let mistake = |message| Error(format!("{}: {message}", file.display()));
        config.roles.check(None).map_err(mistake)?;
        if let Some(generated) = &config.generated {
            generated.check().map_err(mistake)?;
        }
        let keys = Keys::of(&text);
        Ok(Loaded { config, keys })
    }

    /// Everything in the file that can run code, in a form the user can read. The user must
    /// trust this list before it is used. Environment variables count, because variables
    /// such as `PATH` decide which program runs.
    pub fn commands(&self) -> Vec<String> {
        let env = self.workspace.env.iter();
        env.map(|(name, value)| format!("env: {name}={value}"))
            .chain(self.workspace.setup.iter().map(|c| format!("setup: {c}")))
            .chain(self.checks.commands.iter().map(|c| format!("check: {c}")))
            .chain((self.generated.iter()).map(|made| format!("generated: {}", made.command)))
            .collect()
    }

    /// What the user has to look at before `commands` may be used. The list is trusted only as
    /// a whole. Check the same value that is used afterwards, because the file can change.
    pub fn untrusted(&self, trusted: &[String]) -> Vec<String> {
        let mut commands = self.commands();
        if commands == trusted {
            commands.clear();
        }
        commands
    }
}

/// An editor that is just saving can leave a file incomplete, empty or missing for this long.
const SAVING: Duration = Duration::from_secs(1);

/// The names of everything that a file sets, such as `checks` and `checks.commands`. The settings
/// alone do not say it, because a value in the file can equal the default.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Keys(BTreeSet<String>);

impl Keys {
    /// `text` is that of a valid file.
    fn of(text: &str) -> Self {
        let mut keys = Self::default();
        keys.add("", &toml::from_str(text).unwrap_or_default());
        keys
    }

    fn add(&mut self, above: &str, table: &toml::Table) {
        for (key, value) in table {
            let name = format!("{above}{key}");
            if let toml::Value::Table(table) = value {
                self.add(&format!("{name}."), table);
            }
            self.0.insert(name);
        }
    }

    pub(crate) fn has(&self, name: &str) -> bool {
        self.0.contains(name)
    }
}

/// What was just read from a valid file.
pub(crate) struct Loaded<T> {
    pub(crate) config: T,
    pub(crate) keys: Keys,
}

/// The last valid settings from a file, and what is wrong with the file since then.
#[derive(Debug, Clone, PartialEq)]
pub struct LastValid<T> {
    pub config: T,
    /// What the file set when it was valid, so that the source always belongs to the values in use.
    pub(crate) keys: Keys,
    pub mistake: Option<String>,
}

impl<T: Default + PartialEq> LastValid<T> {
    /// Settings that come from no file.
    pub fn new(config: T) -> Self {
        let keys = Keys::default();
        Self::from(Loaded { config, keys })
    }

    /// Takes over what was just read from the file.
    pub(crate) fn update(&mut self, loaded: Result<Loaded<T>>, file: &Path) {
        if may_be_incomplete(&loaded, file) {
            return;
        }
        match loaded {
            Ok(loaded) => *self = Self::from(loaded),
            Err(error) => {
                let error = error.0.trim_end();
                self.mistake = Some(format!("{error}\nThe last valid settings stay in use."));
            }
        }
    }
}

impl<T> From<Loaded<T>> for LastValid<T> {
    fn from(Loaded { config, keys }: Loaded<T>) -> Self {
        Self {
            config,
            keys,
            mistake: None,
        }
    }
}

/// Whether somebody seems to be saving the file. An empty or missing one means defaults.
fn may_be_incomplete<T: Default + PartialEq>(loaded: &Result<Loaded<T>>, file: &Path) -> bool {
    let is_complete = matches!(loaded, Ok(loaded) if loaded.config != T::default());
    !is_complete && has_just_changed(file)
}

/// Whether the file was written or removed a moment ago.
fn has_just_changed(file: &Path) -> bool {
    let changed = std::fs::metadata(file)
        .or_else(|error| file.parent().map_or(Err(error), std::fs::metadata))
        .and_then(|found| found.modified());
    changed.is_ok_and(|changed| changed.elapsed().is_ok_and(|passed| passed < SAVING))
}

/// The settings of all projects. Everything in the daemon that needs them asks here, so that all
/// use the same ones while a file has a mistake.
#[derive(Default)]
pub struct ProjectConfigs {
    known: RefCell<HashMap<PathBuf, LastValid<ProjectConfig>>>,
    pub(crate) noted: Noted,
}

impl ProjectConfigs {
    /// Reads the file of a project again. Fails if it has a mistake and was never valid before.
    ///
    /// The settings can contain commands that nobody has trusted, also if they are not the newest.
    /// So check [`ProjectConfig::untrusted`] of the result before anything runs them.
    ///
    /// `general` is the provider of roles that name none. It becomes part of the settings, so that
    /// the last valid ones keep a provider that knows their effort.
    pub fn load(&self, project: &Path, general: Provider) -> Result<LastValid<ProjectConfig>> {
        let loaded = self.read(project, general);
        let mut known = self.known.borrow_mut();
        if let Some(last) = known.get_mut(project) {
            last.update(loaded, &project.join(PROJECT_FILE));
            return Ok(last.clone());
        }
        let first = LastValid::from(loaded?);
        known.insert(project.to_owned(), first.clone());
        Ok(first)
    }

    /// The sections for roles that were read last, so that one decision does not see two versions of
    /// the file. Without valid settings, nothing starts, and only those of the user count.
    pub(crate) fn roles(&self, project: &Path, general: Provider) -> Roles {
        if let Some(last) = self.known.borrow().get(project) {
            return last.config.roles.clone();
        }
        match project.is_dir() {
            true => {
                (self.load(project, general)).map_or_else(|_| Roles::default(), |v| v.config.roles)
            }
            false => Roles::default(),
        }
    }

    /// The settings at this moment. Fails if the file has a mistake, and never uses the last valid
    /// ones instead.
    pub(crate) fn now(&self, project: &Path, general: Provider) -> Result<ProjectConfig> {
        if !project.is_dir() {
            return Err(Error(format!("{} no longer exists", project.display())));
        }
        self.read(project, general).map(|loaded| loaded.config)
    }

    fn read(&self, project: &Path, general: Provider) -> Result<Loaded<ProjectConfig>> {
        let file = project.join(PROJECT_FILE);
        let loaded = ProjectConfig::load_with_keys(project).and_then(|mut loaded| {
            let roles = &mut loaded.config.roles;
            roles.name_provider(general);
            let checked = roles.check(None);
            checked.map_err(|message| Error(format!("{}: {message}", file.display())))?;
            Ok(loaded)
        });
        // The file of a missing directory was not removed by anybody.
        if let Ok(Loaded { config, .. }) = &loaded
            && project.is_dir()
            && !may_be_incomplete(&loaded, &file)
        {
            self.noted.note(project, &config.mcp, Rules::of(config));
        }
        loaded
    }
}

/// The text of a settings file. It is empty if the file is missing, which means default settings.
fn read_text(file: &Path) -> Result<String> {
    match std::fs::read_to_string(file) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        read => read.map_err(|error| Error(format!("{}: {error}", file.display()))),
    }
}

fn parse<T: DeserializeOwned>(file: &Path, text: &str) -> Result<T> {
    toml::from_str(text).map_err(|error| Error(format!("{}: {error}", file.display())))
}

fn require_workers(file: &Path, max_workers: usize) -> Result<()> {
    if max_workers == 0 {
        let message = "max_workers must be at least 1. Use `choreographer pause` to stop new work.";
        return Err(Error(format!("{}: {message}", file.display())));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(text: &str) -> Result<ProjectConfig> {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join(PROJECT_FILE), text).unwrap();
        ProjectConfig::load(temp.path())
    }

    #[test]
    fn a_missing_file_means_default_settings() {
        let temp = tempfile::tempdir().unwrap();
        assert_eq!(
            ProjectConfig::load(temp.path()).unwrap(),
            ProjectConfig::default()
        );
        let global = GlobalConfig::load(&temp.path().join("config.toml")).unwrap();
        assert_eq!(global, GlobalConfig::default());
    }

    #[test]
    fn the_focus_mode_can_be_turned_on() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("config.toml");
        for (text, expected) in [("", false), ("focus_mode = true", true)] {
            std::fs::write(&file, text).unwrap();
            assert_eq!(GlobalConfig::load(&file).unwrap().focus_mode, expected);
        }
    }

    #[test]
    fn animations_can_be_turned_off() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("config.toml");
        for (text, expected) in [("", true), ("animations = false", false)] {
            std::fs::write(&file, text).unwrap();
            assert_eq!(GlobalConfig::load(&file).unwrap().animations, expected);
        }
    }

    #[test]
    fn notifications_can_be_turned_off() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("config.toml");
        for (text, expected) in [("", true), ("notifications = false", false)] {
            std::fs::write(&file, text).unwrap();
            assert_eq!(GlobalConfig::load(&file).unwrap().notifications, expected);
        }
        let always = ApproachSetting::Always;
        for (text, expected) in [
            ("", ApproachSetting::Marked),
            ("approach_first = 'always'", always),
        ] {
            std::fs::write(&file, text).unwrap();
            assert_eq!(GlobalConfig::load(&file).unwrap().approach_first, expected);
        }
    }

    #[test]
    fn a_run_gets_the_provider_model_and_effort_of_its_task_role_or_provider() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("config.toml");
        let sections = "[claude]\nmodel = 'opus'\n[codex]\nmodel = 'gpt'\n\
            [[models]]\nname = 'blender'\nprovider = 'codex'\nmodel = 'b'\ngood_for = '3D'\n\
            [[models]]\nname = 'small'\nprovider = 'claude'\nmodel = 'haiku'\neffort = 'low'\n\
            good_for = 'texts'\n[[models]]\nname = 'general'\nmodel = 'g'\ngood_for = 'x'\n";
        let reviewer = "[roles.reviewer]\nprovider = 'codex'\neffort = 'high'";
        let worker = "[roles.worker]\nprovider = 'claude'\nmodel = 'sonnet'\neffort = 'max'";
        for (general, roles, role, chosen, expected) in [
            ("claude", "", Role::Worker, None, "claude opus -"),
            ("codex", "", Role::Planner, None, "codex gpt -"),
            ("claude", reviewer, Role::Worker, None, "claude opus -"),
            ("claude", reviewer, Role::Planner, None, "claude opus -"),
            ("codex", "", Role::Idea, None, "codex gpt -"),
            ("claude", reviewer, Role::Reviewer, None, "codex gpt high"),
            ("claude", reviewer, Role::Comparer, None, "codex gpt high"),
            ("codex", worker, Role::Worker, None, "claude sonnet max"),
            ("codex", worker, Role::Reviewer, None, "codex gpt -"),
            // The choice replaces everything that is set for workers.
            ("codex", worker, Role::Worker, Some("blender"), "codex b -"),
            ("claude", "", Role::Worker, Some("blender"), "codex b -"),
            ("codex", "", Role::Worker, Some("small"), "claude haiku low"),
            ("claude", "", Role::Worker, Some("general"), "claude g -"),
            ("codex", "", Role::Worker, Some("general"), "codex g -"),
        ] {
            let text = format!("provider = '{general}'\n{sections}{roles}");
            std::fs::write(&file, text).unwrap();
            let config = GlobalConfig::load(&file).unwrap();
            let chosen = chosen.map(|name| config.offered_model(name).unwrap());
            let agent = config.agent(&Roles::default(), role, chosen.as_ref());
            assert_eq!(agent.program, agent.provider.as_str());
            let effort = agent.effort.map_or("-", Effort::as_str);
            let found = [agent.program.as_str(), &agent.model.unwrap(), effort].join(" ");
            assert_eq!(found, expected, "{general} {roles} {role:?} {chosen:?}");
        }
        std::fs::write(&file, "provider = 'other'").unwrap();
        assert!(GlobalConfig::load(&file).is_err());
    }

    #[test]
    fn a_role_in_the_project_replaces_the_whole_section_of_the_user() {
        let temp = tempfile::tempdir().unwrap();
        let user_file = temp.path().join("config.toml");
        let general = "[claude]\nmodel = 'opus'\n[codex]\nmodel = 'gpt'\n";
        let claude = "provider = 'claude'\nmodel = 'sonnet'\neffort = 'max'";
        for (role, section) in [(Role::Reviewer, "reviewer"), (Role::Architect, "architect")] {
            let neither = (role == Role::Reviewer).then_some("claude opus -");
            for (user, project, expected) in [
                (None, None, neither),
                (Some(claude), None, Some("claude sonnet max")),
                (None, Some("effort = 'low'"), Some("claude opus low")),
                // Neither the model nor the effort of the user is mixed in.
                (
                    Some(claude),
                    Some("provider = 'codex'"),
                    Some("codex gpt -"),
                ),
                (
                    Some("provider = 'codex'\neffort = 'ultra'"),
                    Some("model = 'haiku'"),
                    Some("claude haiku -"),
                ),
            ] {
                let text = |settings: Option<&str>| {
                    settings.map_or(String::new(), |s| format!("[roles.{section}]\n{s}"))
                };
                std::fs::write(&user_file, format!("{general}{}", text(user))).unwrap();
                std::fs::write(temp.path().join(PROJECT_FILE), text(project)).unwrap();
                let config = GlobalConfig::load(&user_file).unwrap();
                let configs = ProjectConfigs::default();
                let roles = configs.roles(temp.path(), config.provider);
                let agent = match role {
                    Role::Architect => config.architect_agent(&roles),
                    _ => Some(config.agent(&roles, role, None)),
                };
                let found = agent.map(|agent| {
                    let effort = agent.effort.map_or("-", Effort::as_str);
                    [agent.program.as_str(), &agent.model.unwrap(), effort].join(" ")
                });
                assert_eq!(found.as_deref(), expected, "{section} {user:?} {project:?}");
            }
        }
    }

    #[test]
    fn mistakes_in_the_roles_of_a_project_are_reported() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join(PROJECT_FILE);
        let configs = ProjectConfigs::default();
        write_earlier(&file, "[roles.worker]\neffort = 'ultra'");
        let valid = configs.load(temp.path(), Provider::Codex).unwrap();
        for (text, expected) in [
            ("[roles.architect]", "[roles.architect] is empty"),
            ("[roles.conflicts]", "[roles.conflicts] is empty"),
            (
                "[roles.planner]\nmodel = ' '",
                "the model in [roles.planner]",
            ),
            // The general provider counts if the section names none.
            (
                "[roles.worker]\neffort = 'ultra'",
                "which Claude does not know",
            ),
        ] {
            write_earlier(&file, text);
            let broken = configs.load(temp.path(), Provider::Claude).unwrap();
            let mistake = broken.mistake.unwrap();
            assert!(
                mistake.contains(PROJECT_FILE) && mistake.contains(expected),
                "{mistake}"
            );
            assert_eq!(broken.config, valid.config);
        }
    }

    #[test]
    fn mistakes_in_the_models_are_reported() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("config.toml");
        let load = |text: &str| {
            std::fs::write(&file, text).unwrap();
            GlobalConfig::load(&file)
        };
        let small = "[[models]]\nname = 'small'\nmodel = 'haiku'\ngood_for = 'texts'\n";
        let config = load(&format!("{small}effort = 'low'")).unwrap();
        assert_eq!(config.offered_models()[0].effort, Some(Effort::Low));
        for (text, expected) in [
            ("[roles.worker]\neffort = 'huge'".to_owned(), "`xhigh`"),
            ("max_idea_messages = 0".into(), "at least 1"),
            ("max_change_requests = 0".into(), "at least 1"),
            ("[roles.worker]\nmodel = ''".into(), "[roles.worker]"),
            ("[roles.tester]\nmodel = 'x'".into(), "tester"),
            ("[roles.conflicts]".into(), "[roles.conflicts] is empty"),
            ("[roles.architect]".into(), "[roles.architect] is empty"),
            ("[roles.conflicts]\nmodel = ' '".into(), "[roles.conflicts]"),
            (format!("{small}{small}"), "twice"),
            (small.replace("small", "default"), "cannot be a name"),
            (small.replace("texts", " "), "good_for"),
            (small.replace("good_for", "good"), "good"),
            (
                "[claude.planner]\nmodel = 'x'".into(),
                "[claude.planner] is now [roles.planner]",
            ),
            (
                "[claude]\nworker = { effort = 'low' }".into(),
                "[claude.worker] is now [roles.worker]",
            ),
            (
                "[claude.reviewer]".into(),
                "[claude.reviewer] is now [roles.reviewer]",
            ),
            (
                small.replace("[[models", "[[claude.models"),
                "[[claude.models]] is now [[models]]",
            ),
            (
                "[roles.reviewer]\neffort = 'ultra'".into(),
                "which Claude does not know. It knows: low, medium, high, xhigh, max",
            ),
            (
                "[roles.reviewer]\nprovider = 'codex'\neffort = 'huge'".into(),
                "`ultra`",
            ),
            (
                format!("provider = 'codex'\n{small}provider = 'claude'\neffort = 'persistent'"),
                "\"small\" in [[models]] has effort = \"persistent\"",
            ),
            (
                format!("provider = 'codex'\n{small}provider = 'claude'\n{small}"),
                "twice",
            ),
        ] {
            let error = load(&text).unwrap_err().to_string();
            assert!(
                error.contains("config.toml") && error.contains(expected),
                "{error}"
            );
        }
        // Only the user's own settings can offer models.
        std::fs::write(temp.path().join(PROJECT_FILE), small).unwrap();
        assert!(ProjectConfig::load(temp.path()).is_err());
    }

    #[test]
    fn everything_that_runs_code_needs_trust() {
        let config = load(
            r#"
            max_workers = 2
            [workspace]
            copy = [".env"]
            clone = ["node_modules"]
            env = { CARGO_INCREMENTAL = "0" }
            setup = ["npm install"]
            [checks]
            commands = ["npm test"]
            [generated]
            paths = ["./dist/"]
            command = "npm run build"
            "#,
        )
        .unwrap();
        assert_eq!(config.max_workers, 2);
        assert_eq!(
            config.commands(),
            [
                "env: CARGO_INCREMENTAL=0",
                "setup: npm install",
                "check: npm test",
                "generated: npm run build"
            ]
        );
        let generated = config.generated.unwrap();
        assert!(generated.has("dist/app.js") && !generated.has("dist2/app.js"));
        for wrong in [
            "paths = ['dist']",
            "paths = []\ncommand = 'x'",
            "paths = ['.']\ncommand = 'x'",
            "paths = ['../dist']\ncommand = 'x'",
            "paths = ['dist']\ncommand = ' '",
        ] {
            assert!(load(&format!("[generated]\n{wrong}")).is_err(), "{wrong}");
        }
    }

    #[test]
    fn some_paths_always_need_a_human_review() {
        let review = load("[review]\nhuman_paths = [\"db/\", \"Cargo.toml\"]").unwrap();
        let needs = |file: &str| review.review.needs_human(&[file.to_owned()]);
        assert!(needs("db/schema.sql") && needs("Cargo.toml"));
        assert!(!needs("dbx/schema.sql") && !needs("src/Cargo.toml"));
        assert!(
            load("[review]\nalways_human = true")
                .unwrap()
                .review
                .needs_human(&[])
        );
    }

    #[test]
    fn mistakes_are_reported_instead_of_ignored() {
        let message = |text| load(text).unwrap_err().to_string();
        assert!(message("max_worker = 2").contains("max_worker"));
        assert!(message("max_workers = 0").contains("at least 1"));
        let long = message("[commits]\nmessage = \"long\"");
        assert!(
            long.contains(PROJECT_FILE) && long.contains("`short`"),
            "{long}"
        );
    }

    #[test]
    fn both_files_take_a_theme_or_one_for_each_background() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("config.toml");
        let one = ThemeSetting::One("nord".into());
        let both = ThemeSetting::Both {
            light: "my \"light\"".into(),
            dark: "nord".into(),
        };
        for theme in [one, both] {
            // This is also what the TUI tells the user to add.
            let text = theme.line();
            assert_eq!(load(&text).unwrap().theme, Some(theme.clone()));
            std::fs::write(&file, text).unwrap();
            assert_eq!(GlobalConfig::load(&file).unwrap().theme, Some(theme));
        }
        for wrong in [
            "7",
            "['nord']",
            "{ light = 'nord' }",
            "{ light = 'nord', dark = 7 }",
            "{ light = 'a', dark = 'b', night = 'c' }",
        ] {
            let error = load(&format!("theme = {wrong}")).unwrap_err().to_string();
            let forms = "expected theme = \"nord\" or theme = { light = \"gruvbox-light\", dark = ";
            assert!(error.contains(forms), "{error}");
        }
    }

    /// Writes a file as if that was a while ago.
    fn write_earlier(file: &Path, text: &str) {
        std::fs::write(file, text).unwrap();
        let earlier = std::time::SystemTime::now() - 2 * SAVING;
        let file = std::fs::File::options().append(true).open(file).unwrap();
        file.set_modified(earlier).unwrap();
    }

    #[test]
    fn a_mistake_keeps_the_last_valid_settings_until_it_is_corrected() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join(PROJECT_FILE);
        let configs = ProjectConfigs::default();
        write_earlier(&file, "max_worker = 1");
        assert!(
            configs.load(temp.path(), Provider::Claude).is_err(),
            "nothing was valid yet"
        );

        write_earlier(&file, "max_workers = 7");
        let valid = configs.load(temp.path(), Provider::Claude).unwrap();
        assert_eq!((valid.config.max_workers, &valid.mistake), (7, &None));

        // An editor is just saving.
        for text in ["", "max_wor"] {
            std::fs::write(&file, text).unwrap();
            assert_eq!(
                configs.load(temp.path(), Provider::Claude).unwrap(),
                valid,
                "{text}"
            );
        }
        write_earlier(&file, "max_worker = 1");
        let broken = configs.load(temp.path(), Provider::Claude).unwrap();
        assert_eq!(broken.config, valid.config);
        let mistake = broken.mistake.unwrap();
        assert!(mistake.contains(PROJECT_FILE) && mistake.contains("max_worker"));

        std::fs::write(&file, "max_workers = 8").unwrap();
        let corrected = configs.load(temp.path(), Provider::Claude).unwrap();
        assert_eq!((corrected.config.max_workers, corrected.mistake), (8, None));
        write_earlier(&file, "");
        let empty = configs.load(temp.path(), Provider::Claude).unwrap();
        assert_eq!(empty, LastValid::new(ProjectConfig::default()));
    }

    #[test]
    fn copied_paths_cannot_leave_the_project() {
        for path in ["../secrets", "/etc", "a/../../b", ""] {
            let error = load(&format!("[workspace]\ncopy = [\"{path}\"]")).unwrap_err();
            assert!(error.to_string().contains("inside the project"), "{path}");
        }
    }
}

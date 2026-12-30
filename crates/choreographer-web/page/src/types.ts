// Made from the Rust types by `bin/build-web`.

export type AssignmentId = number;
export type FromPage = { "type": "list_projects", } | { "type": "open_project", project: ProjectId, } | { "type": "pause_project", project: ProjectId, } | { "type": "resume_project", project: ProjectId, };
export type Live = {
/**
 * A project that was opened before, or none for the list of all.
 */
project: ProjectId | null, };
export type MergedWork = { assignment: AssignmentId,
/**
 * Work outside of the plan has none.
 */
task: TaskId | null, title: string, };
export type NoDaemon = "not_running" | "incompatible";
export type Pair = { code: string, };
export type Paired = { secret: string, };
export type Project = { id: ProjectId, path: string, state: ProjectState, clients: number, runs: number, max_workers: number,
/**
 * All projects together use as many workers as the global settings allow, so nothing can
 * start here, even if this project uses fewer than it may.
 */
all_busy: boolean,
/**
 * The planner is working. It does not count as a worker.
 */
planning: boolean,
/**
 * The model of the planner's newest run, once its agent has named it.
 */
planner_model: string | null, usage: ProjectUsage,
/**
 * Why new work cannot start, such as too little disk space.
 */
problem: string | null,
/**
 * What is wrong in the settings files. Work goes on with the last valid settings.
 */
mistakes: Array<string>,
/**
 * Commands from `choreographer.toml` that the user has not agreed to run.
 */
untrusted: Array<string>,
/**
 * Merged work that the main branch does not have yet, if there is any.
 */
ready_for_main: ReadyForMain | null,
/**
 * The merged files have no instructions for agents, and the user has not answered the hint.
 */
lacks_instructions: boolean, };
export type ProjectId = number;
export type ProjectState = "active" | "draining" | "idle" | "paused" | "stopped";
export type ProjectUsage = {
/**
 * All runs, including those of the planner and of cancelled work.
 */
total: Usage, planner: Usage, };
export type ReadyForMain = {
/**
 * Unknown if the branch has an unusual name that is not in `choreographer.toml`.
 */
main: string | null,
/**
 * The newest merged commit.
 */
commit: string, commits: number,
/**
 * The work that these commits belong to, the newest first.
 */
work: Array<MergedWork>, };
export type TaskId = number;
export type ToPage = { "type": "projects", projects: Array<Project>, } | { "type": "project", project: Project, } | { "type": "done", } | { "type": "no_daemon", reason: NoDaemon, } | { "type": "failed", message: string, };
export type Usage = {
/**
 * Millionths of a US dollar.
 */
micro_usd: number,
/**
 * An agent ran without reporting its cost, so the real sum is higher.
 */
is_minimum: boolean, };

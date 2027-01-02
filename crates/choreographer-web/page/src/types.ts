// Made from the Rust types by `bin/build-web`.

export type About = { "type": "proposal", id: ProposalId, } | { "type": "question", work: AssignmentId | null, id: QuestionId, } | { "type": "idea", id: IdeaId,
/**
 * It is about its draft, and not about its questions.
 */
has_draft: boolean, } | { "type": "approach", id: AssignmentId, version: number, } | { "type": "review", id: AssignmentId, } | { "type": "work", id: AssignmentId, };
export type Advice = {
/**
 * Such as "Codex, a connected agent, recommends".
 */
who: string,
/**
 * An answer in own words, or what has to be different. Often empty.
 */
what: Array<Block>,
/**
 * Can be empty.
 */
reason: Array<Block>, };
export type After = { "type": "draft", number: number, } | { "type": "plan", task: TaskId, } | { "type": "missing", };
export type Agent = { icon: Icon,
/**
 * What it works on, all tasks of a group.
 */
tasks: Array<TaskId>,
/**
 * Its role, with the title of its work if that has no task.
 */
name: string,
/**
 * Its step, or else the words of its state.
 */
does: string,
/**
 * The planner and its architect have none.
 */
work: AssignmentId | null,
/**
 * The task at which it is shown, for a group the first. Nothing if it is about no task.
 */
task: TaskId | null,
/**
 * Nothing if it has not said any, or does something else now.
 */
steps: Steps | null,
/**
 * That of its work. Nothing if it is not known.
 */
time: Elapsed | null, };
export type Amount = { amount: string, name: string, };
export type Answer = {
/**
 * Counts from 1, like the options.
 */
question: number, options: Array<number>,
/**
 * An answer in own words. It replaces the options, or adds to them if several can be chosen.
 */
own: string, comment: string, };
export type AnsweredBy = {
/**
 * Such as "Answered by Codex, a connected agent".
 */
words: string,
/**
 * Milliseconds since the Unix epoch.
 */
at: number, question: Array<Block>, answer: Array<Block>, reason: Array<Block>, };
export type Arrangement = { width: number, height: number,
/**
 * The size of every box.
 */
box_width: number, box_height: number, boxes: Array<TaskBox>, ways: Array<Way>, };
export type AskNotifications = { "type": "read", } | { "type": "turn_on", subscription: Subscription, } | { "type": "turn_off", } | { "type": "test", } | { "type": "test_later", };
export type Asked = { text: Array<Block>, options: Array<AskedOption>, };
export type AskedOption = { title: Array<Block>, is_recommended: boolean, };
export type AssignmentId = number;
export type Author = { "type": "user", } | { "type": "planner", } | { "type": "agent", } | { "type": "architect", } | { "type": "report", icon: Icon | null, };
export type Block = { "type": "paragraph", content: Array<Inline>, } | { "type": "heading",
/**
 * From 1 to 6.
 */
level: number, content: Array<Inline>,
/**
 * What an [`Inline::Place`] calls it. Only in a file.
 */
id?: string, } | { "type": "code", text: string, } | { "type": "quote", blocks: Array<Block>, } | { "type": "list", items: Array<ListItem>, } | { "type": "table", head: Array<Array<Inline>>, rows: Array<Array<Array<Inline>>>, } | { "type": "rule", };
export type BoardCard = { task: TaskId | null,
/**
 * Only for work outside of the plan.
 */
work: AssignmentId | null,
/**
 * Its place among the coming tasks, such as "1st".
 */
place: string | null,
/**
 * The other tasks of its group.
 */
with: Array<TaskId>, };
export type BoardColumn = { column: Column, name: string,
/**
 * What to say without cards.
 */
nothing: string,
/**
 * In their order.
 */
cards: Array<BoardCard>, };
export type CallState = "running" | "worked" | "failed" | "unfinished";
export type Change = { kind: ChangeKind,
/**
 * Nothing for a milestone.
 */
task: TaskId | null, title: string, details: Array<ChangeDetail>, };
export type ChangeDetail = { "type": "line", text: string, } | { "type": "text",
/**
 * Such as "Instructions". The description has none.
 */
name: string | null, text: Array<Block>,
/**
 * The text that it replaces. Empty if there was none.
 */
old: Array<Block>, };
export type ChangeKind = "added" | "changed" | "removed";
export type ChangedFile = { name: string, added: number, removed: number, lines: Array<Line>, };
export type Check = { command: string, passed: boolean,
/**
 * The last lines.
 */
output: string, };
export type CodeLine = { text: string,
/**
 * The same as [`Line::looks`].
 */
looks?: Array<number>, };
export type Column = "on_hold" | "next" | "working" | "needs_you" | "done";
export type DecidedApproach = { work: AssignmentId, version: number,
/**
 * Such as "Codex, a connected agent, approved this approach."
 */
words: string, };
export type Decision = {
/**
 * Higher numbers are newer.
 */
id: number,
/**
 * Such as "Codex, a connected agent".
 */
who: string,
/**
 * Milliseconds since the Unix epoch.
 */
at: number,
/**
 * More than one only for a group. None if it is about no work.
 */
tasks: Array<TaskId>,
/**
 * The idea that it is about.
 */
idea: IdeaId | null,
/**
 * The title of the work, or what else it is about.
 */
about: string,
/**
 * Only for an approach, such as "Approved the approach, version 2", and for finished work.
 */
decided: string | null,
/**
 * What has to be different in the approach.
 */
comment: Array<Block>,
/**
 * What has to be different in the finished work.
 */
changes: Array<Block>, question: Array<Block>, answer: Array<Block>,
/**
 * There is more than one question.
 */
has_several: boolean, reason: Array<Block>, is_read: boolean, };
export type DraftPart = {
/**
 * Stays the same when the agent changes it. Nobody sees it.
 */
key: string,
/**
 * Another one says that the user would see a difference.
 */
mark: string,
/**
 * Nothing for a milestone.
 */
number: number | null, title: string,
/**
 * Such as "milestone Checkout".
 */
milestone: string | null, after: Array<After>, text: Array<Block>, };
export type Drawn = { "type": "markdown", blocks: Array<Block>, } | { "type": "svg", };
export type EarlierComment = {
/**
 * The name of the file.
 */
file: string,
/**
 * Like [`Line::number`]. Nothing for the whole file.
 */
number: number | null, is_removed: boolean, text: string, };
export type Elapsed = { "type": "since", at: number, } | { "type": "over", words: string, };
export type Ending = {
/**
 * Such as "merged".
 */
words: string,
/**
 * In milliseconds since the Unix epoch.
 */
at: number, };
export type Entry = {
/**
 * Stays the same when the entry changes: the numbers of the run and of the entry in it.
 */
id: string, said: Said,
/**
 * When it began, as long as it runs or waits. Milliseconds since the Unix epoch.
 */
since?: number,
/**
 * How long it took, in milliseconds, once it has ended. Nothing if that is not known.
 */
took?: number,
/**
 * Only there if [`FromPage::ReadEntry`] has more to show. Another number says that this has
 * changed.
 */
version?: number, };
export type FileContent = { "type": "text", lines: Array<CodeLine>,
/**
 * How else it can be shown.
 */
drawn?: Drawn, } | { "type": "image", } | { "type": "too_large", } | { "type": "binary", } | { "type": "link", target: string, } | { "type": "submodule", commit: string, } | { "type": "missing", };
export type FileKind = "file" | "link" | "submodule";
export type FileList = { "type": "no_branch", } | { "type": "unchanged", } | { "type": "files", commit: string,
/**
 * Folders follow from the paths.
 */
files: Array<ListedFile>,
/**
 * How many more there are.
 */
left_out: number, roots: Roots, };
export type FreshStart = "waits" | "runs";
export type FromPage = { "type": "list_projects", } | { "type": "open_project", project: ProjectId, } | { "type": "pause_project", project: ProjectId, } | { "type": "start_fresh", project: ProjectId, } | { "type": "resume_project", project: ProjectId, } | { "type": "answer_question", project: ProjectId, work: AssignmentId | null, question: QuestionId, answers: Array<Answer>, } | { "type": "dismiss_question", project: ProjectId, question: QuestionId, } | { "type": "accept_proposal", project: ProjectId, proposal: ProposalId, revision: number, } | { "type": "reject_proposal", project: ProjectId, proposal: ProposalId, comment: string, } | { "type": "approve_approach", project: ProjectId, work: AssignmentId, version: number, answers: Array<Answer>, } | { "type": "comment_approach", project: ProjectId, work: AssignmentId, version: number, comment: string, answers: Array<Answer>, } | { "type": "read_review", project: ProjectId, work: AssignmentId, } | { "type": "read_task", project: ProjectId, task: TaskId, } | { "type": "read_graph", project: ProjectId, finished: boolean, } | { "type": "read_usage", project: ProjectId,
/**
 * The name of the time zone of the device, such as "Europe/Berlin". Days begin there.
 */
zone: string, } | { "type": "read_settled", project: ProjectId, before: number | null, } | { "type": "mark_settled_read", project: ProjectId, decision: number, and_older: boolean, } | { "type": "list_files", project: ProjectId,
/**
 * The commit of the list that the page has.
 */
known: string | null, } | { "type": "read_file", project: ProjectId,
/**
 * Exactly as in [`ListedFile::path`].
 */
path: string, } | { "type": "read_output", project: ProjectId, work: AssignmentId,
/**
 * The entries that were running in the last answer. They are in the next one, too,
 * also if they are not among the newest any more.
 */
running: Array<string>, } | { "type": "read_older_output", project: ProjectId, work: AssignmentId, before: string, } | { "type": "read_entry", project: ProjectId, work: AssignmentId, entry: string, } | { "type": "read_since", project: ProjectId, work: AssignmentId, commit: string, } | { "type": "approve_work", project: ProjectId, work: AssignmentId, commit: string, } | { "type": "request_changes", project: ProjectId, work: AssignmentId, commit: string,
/**
 * About the work as a whole. May be empty if there are others.
 */
comment: string,
/**
 * On what was shown in this commit.
 */
placed: Array<PlacedComment>,
/**
 * On earlier versions of the work.
 */
earlier: Array<EarlierComment>, } | { "type": "reject_work", project: ProjectId, work: AssignmentId, reason: string, } | { "type": "retry_work", project: ProjectId, work: AssignmentId, } | { "type": "cancel_work", project: ProjectId, work: AssignmentId, } | { "type": "start_idea", project: ProjectId, text: string,
/**
 * The tokens of [`ToPage::Uploaded`].
 */
images: Array<string>, } | { "type": "tell_idea", project: ProjectId, idea: IdeaId, text: string, images: Array<string>, } | { "type": "answer_idea", project: ProjectId, idea: IdeaId, question: QuestionId, answers: Array<Answer>, } | { "type": "dismiss_idea_question", project: ProjectId, idea: IdeaId, question: QuestionId, } | { "type": "decide_rest", project: ProjectId, idea: IdeaId, } | { "type": "plan_idea", project: ProjectId, idea: IdeaId,
/**
 * That of [`IdeaDraft::mark`].
 */
draft: string, } | { "type": "close_idea", project: ProjectId, idea: IdeaId, } | { "type": "reopen_idea", project: ProjectId, idea: IdeaId, } | { "type": "stop_architect", project: ProjectId, idea: IdeaId | null,
/**
 * When the question was asked that the user saw. Another one is not stopped.
 */
since: number, } | { "type": "hand_over", project: ProjectId, what: Handed, } | { "type": "take_back", project: ProjectId, what: Handed,
/**
 * Since when it had the decision that the user saw. Another one is not stopped.
 */
since: number, } | { "type": "tell_planner", project: ProjectId, text: string,
/**
 * The tokens of [`ToPage::Uploaded`].
 */
images: Array<string>, };
export type Handed = { "type": "proposal", id: ProposalId,
/**
 * That of the plan on which the user saw it.
 */
revision: number, } | { "type": "question", work: AssignmentId | null, id: QuestionId, } | { "type": "idea_question", idea: IdeaId, id: QuestionId, };
export type Held = {
/**
 * Such as "Claude limit reached, continues at 00:20", in local time, or "Claude is not logged
 * in, run `claude auth login`".
 */
text: string,
/**
 * Work that is queued or waits for an agent's review.
 */
work: Array<AssignmentId>,
/**
 * Tasks that could start. A group is there with its first task.
 */
tasks: Array<TaskId>,
/**
 * The planner has something to do.
 */
planner: boolean,
/**
 * Ideas whose agent has something to answer.
 */
ideas: Array<IdeaId>, };
export type Icon = "working" | "agent_reviews" | "merging" | "on_hold" | "comes_after" | "waits_for_turn" | "needs_instructions" | "done" | "cancelled" | "answer" | "approach" | "review" | "failed" | "plan" | "planner" | "idea" | "draft" | "warning";
export type IdeaDecision = { text: Array<Block>,
/**
 * Such as "you".
 */
who: string, };
export type IdeaDraft = {
/**
 * Another one says that the draft is another one.
 */
mark: string,
/**
 * Why it does not fit the plan any more.
 */
misfit: string | null, parts: Array<DraftPart>, };
export type IdeaId = number;
export type IdeaStatus = "works" | "asks_architect" | "failed" | "asks" | "draft" | "open" | "planned" | "closed";
export type ImageId = number;
export type Inline = { "type": "text", text: string, } | { "type": "code", text: string, } | { "type": "emphasis", content: Array<Inline>, } | { "type": "strong", content: Array<Inline>, } | { "type": "strikethrough", content: Array<Inline>, } | { "type": "link", address: string, content: Array<Inline>, } | { "type": "file", path: string, content: Array<Inline>, } | { "type": "place", id: string, content: Array<Inline>, } | { "type": "picture", path: string,
/**
 * What it shows, or else how the text names it.
 */
name: string, };
export type Item = {
/**
 * Its number. Work outside of the plan has none.
 */
task: TaskId | null,
/**
 * Nothing until the work on the task has started.
 */
work: AssignmentId | null, title: string, icon: Icon,
/**
 * What its state is called.
 */
words: Array<Words>,
/**
 * What follows these words. Nothing if it is not known or the work has not started.
 */
time: Elapsed | null, };
export type LimitLevel = "good" | "warning" | "bad" | "quiet";
export type LimitWindow = {
/**
 * Such as "5h".
 */
name: string,
/**
 * In percent. Nothing if the provider has not said it.
 */
left: number | null,
/**
 * Nothing is left, whatever the number says.
 */
is_reached: boolean,
/**
 * The same in words, such as "61% left".
 */
words: string, level: LimitLevel,
/**
 * In milliseconds since the Unix epoch, like the next.
 */
resets_at: number | null, reported_at: number, };
export type Line = { kind: LineKind,
/**
 * In the new file, or in the old one if it was removed.
 */
number: number | null, text: string,
/**
 * The colors of the text from its start: how many UTF-16 units, then their look, and so on.
 * The rest is plain. For the looks, see `looks` in `review.rs`. Numbers alone, because there
 * can be many thousand lines.
 */
looks?: Array<number>, };
export type LineKind = "hunk" | "added" | "removed" | "context" | "note";
export type ListItem = {
/**
 * Nothing in a list without numbers.
 */
number: number | null, blocks: Array<Block>, };
export type ListedFile = {
/**
 * From the root of the repository. Only to ask for the file, because it can contain anything.
 */
path: string,
/**
 * The path to show, with as many parts, if it is not the same.
 */
shown?: string,
/**
 * Nothing for a normal file.
 */
kind?: FileKind, };
export type ListedIdea = { id: IdeaId, title: string, status: IdeaStatus,
/**
 * The user has to do something, apart from reading an answer.
 */
waits: boolean,
/**
 * Milliseconds since the Unix epoch, like the next.
 */
changed_at: number,
/**
 * When an agent wrote last. If that is not known exactly, it is later. The device knows what
 * its user has read.
 */
answered_at: number,
/**
 * Why the agent failed. It then waits until the user writes again.
 */
problem: string | null,
/**
 * How many groups of questions wait for the user, without those that the architect decides.
 */
questions: number, decisions: number,
/**
 * How many tasks of the plan came from it.
 */
planned: number, };
export type ListedStep = { text: string, state: StepPlace, };
export type Live = {
/**
 * A project that was opened before, or none for the list of all.
 */
project: ProjectId | null,
/**
 * Only the conversation about this idea of the project, beside the connection for the project.
 */
idea: IdeaId | null, };
export type Look = {
/**
 * For the parts of the browser, such as scroll bars.
 */
is_light: boolean,
/**
 * The values of the variables in `base.css`, by their names without `--`.
 */
colors: { [key in string]: string }, };
export type Measured = {
/**
 * The parts of the columns in their order, and then what is not in them.
 */
amounts: Array<Amount>,
/**
 * What the numbers leave out.
 */
notes: Array<string>,
/**
 * The size at the top of the axis.
 */
top: number,
/**
 * The numbers at the top, in the middle and at the bottom.
 */
marks: [string, string, string], columns: Array<SpentColumn>, kinds: Array<SpentKind>,
/**
 * The largest first, and the last one can stand for all others.
 */
tasks: Array<SpentRow>, milestones: Array<SpentRow>, };
export type MergedWork = { assignment: AssignmentId,
/**
 * Work outside of the plan has none.
 */
task: TaskId | null, title: string, };
export type Message = { id: number, from: Author,
/**
 * Which connected agent answered a question with it, or wrote it in an idea. It takes the place
 * of the name.
 */
who: string | null,
/**
 * Milliseconds since the Unix epoch.
 */
at: number,
/**
 * Empty if the message asks something.
 */
text: Array<Block>,
/**
 * What the planner asks with this message. The question has the ID of the message.
 */
asks: Array<Asked>,
/**
 * The question that this message answers, if that is not the message before it.
 */
answers: string | null,
/**
 * It is a question to the architect.
 */
for_architect: boolean, images: Array<Picture>,
/**
 * The planner was interrupted while it wrote this.
 */
is_unfinished: boolean,
/**
 * What the user wrote, so that the page recognises what it has sent.
 */
source: string | null, };
export type Need = { icon: Icon, words: string,
/**
 * The tasks of the work that it is about. Often none.
 */
tasks: Array<TaskId>, title: string,
/**
 * What the user decides about. A note about the project has none.
 */
about: About | null,
/**
 * Since when it waits, in milliseconds since the Unix epoch. Nothing if that is not known.
 */
since: number | null, };
export type NewChanges = {
/**
 * Like that of a review.
 */
total: string,
/**
 * Empty if nothing differs.
 */
files: Array<ChangedFile>,
/**
 * The files that also show how the work was fitted to the merged work, with conflict markers.
 */
conflicts: Array<string>, };
export type NoDaemon = "not_running" | "incompatible";
export type NotificationTest = { "type": "none", } | { "type": "waiting", } | { "type": "accepted", } | { "type": "ended", } | { "type": "failed", message: string, };
export type Notifications = {
/**
 * Our public key. A subscription for another one is useless.
 */
key: string,
/**
 * Where it sends to. Nothing if they are off.
 */
endpoint: string | null, test: NotificationTest, };
export type OpenApproach = { work: AssignmentId, version: number,
/**
 * The title of the work.
 */
from: string, tasks: Array<TaskId>, text: Array<Block>,
/**
 * What connected agents recommend for all of it.
 */
advice: Array<Advice>,
/**
 * Often none.
 */
parts: Array<QuestionPart>, };
export type OpenFailure = { work: AssignmentId,
/**
 * The title of the work.
 */
from: string, tasks: Array<TaskId>,
/**
 * Empty if nobody has said it.
 */
reason: Array<Block>, };
export type OpenFile = {
/**
 * Its path, to show.
 */
name: string, commit: string | null,
/**
 * In bytes. Only files and links have one.
 */
size: number | null, content: FileContent, };
export type OpenProposal = { id: ProposalId,
/**
 * Such as "The planner proposes".
 */
who: string, reason: Array<Block>,
/**
 * The findings and decisions behind it, a line for each.
 */
causes: Array<string>,
/**
 * The revision of the plan on which `changes` build.
 */
revision: number,
/**
 * Why it does not fit the plan any more. Then it can only be rejected.
 */
problem: string | null,
/**
 * What is new comes first, and what is removed last.
 */
changes: Array<Change>, architect: WithArchitect | null, };
export type OpenQuestion = {
/**
 * Nothing if the planner asks.
 */
work: AssignmentId | null, id: QuestionId,
/**
 * The planner, or the title of the work.
 */
from: string, tasks: Array<TaskId>,
/**
 * All of them are answered together.
 */
parts: Array<QuestionPart>, architect: WithArchitect | null, };
export type OpenReview = { work: AssignmentId,
/**
 * The title of the work.
 */
from: string,
/**
 * A rejection puts them on hold.
 */
tasks: Array<TaskId>, why: WhyToLook | null,
/**
 * Of the worker, because of its research. Often empty.
 */
decision: Array<Block>, summary: Array<Block>,
/**
 * What the worker suggests for the documentation. Often none.
 */
suggestions: Array<Suggested>,
/**
 * Only for a group: what became of each task.
 */
results: Array<TaskOutcome>,
/**
 * What the worker has read during the work, the oldest first.
 */
told: Array<Told>,
/**
 * What connected agents recommend about its newest version, the oldest first.
 */
advice: Array<WorkAdvice>,
/**
 * The last times that connected agents sent it back, the newest first.
 */
sent_back: Array<SentBack>, };
export type Overview = {
/**
 * The most important first.
 */
needs: Array<Need>,
/**
 * What the architect decides now, and since when. It does not wait for the user. Questions of
 * ideas are not there, because the ideas have them.
 */
with_architect: Array<Need>,
/**
 * Those that run now.
 */
agents: Array<Agent>, };
export type Pair = { code: string, };
export type Paired = { secret: string, };
export type Permission = "answer_worker_questions" | "answer_planner_questions" | "answer_idea_questions" | "approve_approaches" | "message_workers" | "message_ideas" | "retry_and_cancel_work" | "recommend_work_decisions" | "request_work_changes" | "approve_work";
export type Permissions = {
/**
 * What the file asks for. Empty if it has a mistake.
 */
requested: Array<Permission>,
/**
 * What the user has confirmed. It only counts together with the request.
 */
confirmed: Array<Permission>,
/**
 * What the user has seen without confirming it, or has revoked.
 */
seen: Array<Permission>,
/**
 * The file cannot be read, so nothing counts now.
 */
has_mistake: boolean, };
export type Picture = { id: ImageId, name: string, };
export type PlacedComment = { file: number,
/**
 * Nothing for the whole file.
 */
line: number | null, text: string,
/**
 * The positions are those in [`ToPage::Since`], and not in [`ToPage::Review`].
 */
is_new: boolean, };
export type PlannedTask = { task: TaskId, title: string, };
export type PlannerSession = {
/**
 * How many tokens it had after the last completed turn, if the agent reports it.
 */
size: number | null, fresh_start: FreshStart | null, };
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
planner_model: string | null,
/**
 * Nothing if the planner has no session, so that its next turn starts a new one.
 */
planner_session: PlannerSession | null,
/**
 * When the planner asked the question that the architect has not answered yet, in milliseconds
 * since the Unix epoch. Ideas have their own in [`IdeaSummary`].
 *
 * [`IdeaSummary`]: crate::idea::IdeaSummary
 */
architect_since: number | null, usage: ProjectUsage,
/**
 * Why new work cannot start, such as too little disk space.
 */
problem: string | null,
/**
 * What does not start until the limit of a provider resets. It goes on by itself, so it is no
 * problem.
 */
held_by_limits: Array<Held>,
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
lacks_instructions: boolean,
/**
 * What connected agents may do.
 */
permissions: Permissions,
/**
 * The color theme from `choreographer.toml`. It counts before the one of [`ClientSettings`].
 *
 * [`ClientSettings`]: crate::protocol::ClientSettings
 */
theme: ThemeSetting | null,
/**
 * The project has an architect, from either settings file. An older daemon does not say it, and
 * then the one of [`ClientSettings`] counts.
 *
 * [`ClientSettings`]: crate::protocol::ClientSettings
 */
has_architect: boolean | null, };
export type ProjectId = number;
export type ProjectState = "active" | "draining" | "idle" | "paused" | "stopped";
export type ProjectUsage = {
/**
 * All runs, including those of the planner and of cancelled work.
 */
total: Usage,
/**
 * With the agents of ideas.
 */
planner: Usage,
/**
 * In the conversation with the planner and in ideas.
 */
architect: Usage, };
export type ProposalId = number;
export type QuestionId = number;
export type QuestionOption = { title: Array<Block>, explanation: Array<Block>, recommendations: Array<Recommendation>, advice: Array<Advice>, };
export type QuestionPart = { text: Array<Block>,
/**
 * A recommendation that is about no single option.
 */
note: Recommendation | null,
/**
 * What connected agents recommend, as far as it is about no single option.
 */
advice: Array<Advice>,
/**
 * Without any, the answer is a text.
 */
options: Array<QuestionOption>,
/**
 * Several options can be chosen together.
 */
multiple: boolean, };
export type ReadFileImage = { project: ProjectId,
/**
 * From the root of the repository.
 */
path: string, };
export type ReadImage = { "type": "sent", project: ProjectId, image: ImageId, } | { "type": "seen", project: ProjectId, file: string, };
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
export type Recommendation = {
/**
 * Such as "The planner recommends".
 */
who: string,
/**
 * Can be empty.
 */
reason: Array<Block>, };
export type ReviewedBy = {
/**
 * Such as "Approved by Codex, a connected agent".
 */
words: string,
/**
 * Milliseconds since the Unix epoch.
 */
at: number,
/**
 * Empty if it was approved.
 */
changes: Array<Block>, reason: Array<Block>, };
export type Roots = { projects: Array<string>,
/**
 * What contains the worktrees of the project, each in a directory of its own.
 */
worktrees: Array<string>, };
export type Said = { "type": "text", text: Array<Block>, } | { "type": "line",
/**
 * Such as "runs cargo test".
 */
words: string,
/**
 * In a few words, if there is any.
 */
result: string | null,
/**
 * Nothing if it cannot fail, such as a note.
 */
state: CallState | null,
/**
 * The files of the images that it opened.
 */
images: Array<string>, };
export type Section = {
/**
 * Stays the same while its content changes.
 */
key: string, title: string, open: Array<Item>, finished: Array<Item>,
/**
 * What proposals would add here. Those at the same place are in their order.
 */
sketches: Array<Sketch>,
/**
 * The proposal that would add this milestone, which does not exist yet.
 */
proposal: ProposalId | null, };
export type SeenPicture = {
/**
 * The planner can open the same file several times.
 */
id: string, file: string,
/**
 * The ID of the newest message at that time, or 0.
 */
after: number, };
export type SentBack = {
/**
 * Such as "Codex, a connected agent, sent this work back before".
 */
words: string, changes: Array<Block>,
/**
 * Too long to be shown at once.
 */
is_long: boolean, };
export type SessionState = { "type": "goes_on", question: string, } | { "type": "waits", words: string, } | { "type": "starts_fresh", };
export type SettledApproach = { version: number, words: string, text: Array<Block>,
/**
 * Empty if it was approved.
 */
comment: Array<Block>,
/**
 * Often empty.
 */
answers: Array<Block>, };
export type Sketch = { proposal: ProposalId,
/**
 * The number that it would get. Tasks of several proposals can have the same.
 */
task: TaskId, title: string,
/**
 * The open task of the section that it follows. Without one, it comes before all of them.
 */
after: TaskId | null, };
export type Spent = {
/**
 * No agent has run yet.
 */
is_empty: boolean, today: SpentIn, week: SpentIn, all: SpentIn,
/**
 * What the dollars are.
 */
prices: string, };
export type SpentColumn = {
/**
 * For below it, such as "24 Dec".
 */
label: string,
/**
 * Such as "Thu 24 Dec".
 */
name: string,
/**
 * All digits, and the runs.
 */
numbers: string,
/**
 * The sizes, from the bottom.
 */
parts: Array<number>,
/**
 * Something was used, but nobody knows how much.
 */
is_unknown: boolean, };
export type SpentIn = {
/**
 * Such as "12 runs". Nothing if there was none.
 */
runs: string | null, tokens: Measured, dollars: Measured, };
export type SpentKind = { kind: UsageKind, name: string,
/**
 * Such as "40%".
 */
share: string, size: number, };
export type SpentRow = {
/**
 * Empty for everything that is no task. Several if one worker did them together.
 */
tasks: Array<TaskId>, title: string,
/**
 * How many tasks a milestone has. Can be empty.
 */
count: string, amount: string,
/**
 * The sizes, like those of a column. Nothing for the row that stands for all others.
 */
parts: Array<number> | null, };
export type StepPlace = "done" | "now" | "open";
export type Steps = {
/**
 * The one that it is at now, counted from 1.
 */
number: number, count: number, };
export type Subscription = { endpoint: string,
/**
 * `p256dh` in the browser.
 */
public_key: string,
/**
 * `auth` in the browser.
 */
secret: string, };
export type Suggested = { title: string, details: Array<Block>, };
export type TaskBox = { task: TaskId, column: number, x: number, y: number, };
export type TaskDetails = { task: TaskId, milestone: string | null,
/**
 * These have to be done first.
 */
waits_for: Array<TaskId>,
/**
 * These come after it.
 */
needed_by: Array<TaskId>,
/**
 * Nothing until it has started.
 */
work: AssignmentId | null,
/**
 * Nothing if they are not known, such as for old work.
 */
times: TaskTimes | null,
/**
 * An agent or a merge works on it now, so there is new output.
 */
is_running: boolean,
/**
 * Only while a worker works on it, and often none.
 */
steps: Array<string>,
/**
 * How many of them are finished.
 */
steps_done: number, has_failed: boolean,
/**
 * What became of this task of a group, such as "not necessary: it was there already".
 */
result: string | null,
/**
 * Of the worker, because of its research. Often empty.
 */
decision: Array<Block>,
/**
 * Of finished work, or why it has failed.
 */
summary: Array<Block>,
/**
 * What the worker suggests for the documentation. Often none.
 */
suggestions: Array<Suggested>,
/**
 * The newest version of the approach, if a connected agent decided about it.
 */
approach: SettledApproach | null,
/**
 * The questions of the worker that connected agents answered, the oldest first.
 */
answered: Array<AnsweredBy>,
/**
 * What connected agents decided about the finished work, the oldest first.
 */
reviewed: Array<ReviewedBy>, description: Array<Block>,
/**
 * Empty until the planner has written it.
 */
specification: Array<Block>,
/**
 * Their names.
 */
images: Array<string>,
/**
 * Which model was chosen for it, by whom and why.
 */
model: string | null, group: Together | null, };
export type TaskId = number;
export type TaskOutcome = { task: TaskId,
/**
 * Empty if the plan does not have it any more.
 */
title: string, icon: Icon,
/**
 * Such as "not done".
 */
words: string,
/**
 * Can be empty.
 */
reason: string, };
export type TaskTimes = {
/**
 * In milliseconds since the Unix epoch.
 */
started: number,
/**
 * Nothing if it goes on.
 */
ending: Ending | null,
/**
 * From the start to the end.
 */
total: Elapsed | null,
/**
 * What agents needed of it, in all runs together.
 */
agents: Elapsed | null, };
export type Theme = {
/**
 * The project names it. Otherwise it is also that of the list, and of all others that name
 * none.
 */
is_of_project: boolean, light: Look | null, dark: Look | null, };
export type ThemeSetting = string | { light: string, dark: string, };
export type ToPage = { "type": "projects", projects: Array<Project>, } | { "type": "waiting",
/**
 * Also those where nothing waits, so that the page can tell "nothing" from "unknown".
 */
projects: Array<Waiting>, } | { "type": "project", project: Project,
/**
 * Nothing for a stopped project, and until the server has opened it.
 */
overview: Overview | null, } | { "type": "tasks", sections: Array<Section>, } | { "type": "board",
/**
 * From left to right.
 */
columns: Array<BoardColumn>,
/**
 * The one to look at first.
 */
first: Column, } | { "type": "graph_mark", mark: number, } | { "type": "limits", windows: Array<LimitWindow>, } | { "type": "decisions",
/**
 * How many the user has not read.
 */
unread: number,
/**
 * There are some, also if all are read.
 */
has_any: boolean,
/**
 * Another number says that [`FromPage::ReadSettled`] has another answer now.
 */
mark: number,
/**
 * The approaches whose newest version a connected agent decided about.
 */
approaches: Array<DecidedApproach>, } | { "type": "ideas", ideas: Array<ListedIdea>, } | { "type": "idea_work", working: Array<WorkingIdea>, } | { "type": "idea_questions", questions: Array<OpenQuestion>, } | { "type": "idea_decisions", decisions: Array<IdeaDecision>, } | { "type": "idea_draft",
/**
 * Nothing if there is none that could go into the plan.
 */
draft: IdeaDraft | null,
/**
 * The tasks of the plan that came from this idea.
 */
planned: Array<PlannedTask>, } | { "type": "idea_started", idea: IdeaId, } | { "type": "questions", questions: Array<OpenQuestion>, } | { "type": "proposals", proposals: Array<OpenProposal>, } | { "type": "approaches", approaches: Array<OpenApproach>, } | { "type": "reviews", reviews: Array<OpenReview>, } | { "type": "failures", failures: Array<OpenFailure>, } | { "type": "review",
/**
 * Any later change of the work gives it another one.
 */
commit: string,
/**
 * Failed ones first.
 */
checks: Array<Check>,
/**
 * Such as "3 files, 12 lines added, 4 removed".
 */
total: string, files: Array<ChangedFile>,
/**
 * The user has decided about another version before, so [`FromPage::ReadSince`] may have
 * something.
 */
was_reviewed: boolean,
/**
 * The files of the images that agents opened for this work, the newest first. [`ReadImage`]
 * gets their content.
 */
images: Array<string>, } | { "type": "since", commit: string,
/**
 * Nothing if there is nothing to compare.
 */
changes: NewChanges | null, } | { "type": "task", details: TaskDetails, } | { "type": "settled",
/**
 * The newest first.
 */
entries: Array<Decision>,
/**
 * There are older ones.
 */
has_more: boolean, } | { "type": "graph", graph: Arrangement, } | { "type": "usage", spent: Spent, } | { "type": "output",
/**
 * Without a gap, the newest one last.
 */
entries: Array<Entry>,
/**
 * Older ones that were running, as they are now.
 */
changed: Array<Entry>,
/**
 * The oldest one that the page can ask for.
 */
first: string | null, } | { "type": "entry",
/**
 * Nothing if the daemon does not have the entry any more.
 */
whole: Whole | null,
/**
 * That of the entry, see [`Entry::version`].
 */
version: number | null, } | { "type": "conversation",
/**
 * All messages, or only those that are new or have changed.
 */
messages: Array<Message>,
/**
 * The same for the images that the planner opened, in this order.
 */
seen: Array<SeenPicture>, is_all: boolean,
/**
 * The planner has started a turn with all messages up to this one.
 */
read: number,
/**
 * What the planner does, if it works and writes nothing.
 */
does: string | null, writing: Writing,
/**
 * Nothing if the planner has no session, so that it starts fresh anyway.
 */
session: SessionState | null,
/**
 * When the question was asked that the architect has not answered yet, in milliseconds
 * since the Unix epoch.
 */
architect_since: number | null, } | { "type": "theme", theme: Theme, } | { "type": "architect", is_there: boolean, not_set_up: string, no_question: string, still_asked: string, } | { "type": "uploaded", token: string,
/**
 * How the conversation will call it.
 */
name: string, } | { "type": "files", list: FileList, } | { "type": "file", file: OpenFile, } | { "type": "notifications", state: Notifications, } | { "type": "done", } | { "type": "no_daemon", reason: NoDaemon, } | { "type": "failed", message: string, };
export type Together = { tasks: Array<TaskId>,
/**
 * What they have in common. Can be empty.
 */
text: string, };
export type Told = { who: string, text: Array<Block>, };
export type Usage = {
/**
 * Millionths of a US dollar.
 */
micro_usd: number,
/**
 * An agent ran without reporting its cost, so the real sum is higher.
 */
is_minimum: boolean, };
export type UsageKind = "work" | "conflicts" | "failed_checks" | "requested_changes" | "planning" | "architect" | "reviews" | "other";
export type Waiting = { project: ProjectId, name: string,
/**
 * The same as in [`Overview::needs`].
 */
needs: Array<Need>,
/**
 * The same as in [`Overview::with_architect`].
 */
with_architect: Array<Need>, };
export type Way = { from: TaskId,
/**
 * All tasks that this part leads to.
 */
to: Array<TaskId>,
/**
 * The corners, including both ends.
 */
points: Array<[number, number]>,
/**
 * It ends at a box.
 */
arrives: boolean, };
export type Weight = "note" | "warning" | "problem";
export type Whole = { "type": "text", text: Array<Block>, } | { "type": "plain", text: string, } | { "type": "ended", error: string | null,
/**
 * Actions that were not allowed.
 */
denied: Array<string>, } | { "type": "call" } & WholeCall;
export type WholeCall = {
/**
 * What it was used on, unless the line says all of it.
 */
target: string | null,
/**
 * The result in a few words, unless it is so short that the line has room for all of it.
 */
summary: string | null, steps: Array<ListedStep>,
/**
 * Another command may have changed the files.
 */
maybe_others: boolean,
/**
 * Where lines are left out, a note says how many.
 */
files: Array<ChangedFile>,
/**
 * How many more files changed.
 */
more_files: number,
/**
 * Several lines each. The middle of a long output is missing.
 */
start: string,
/**
 * How many lines are missing between the start and the end.
 */
left_out: number, end: string, };
export type WhyToLook = { text: string, weight: Weight, };
export type WithArchitect = { "type": "deciding",
/**
 * Milliseconds since the Unix epoch.
 */
since: number,
/**
 * To take it back also stops something else.
 */
stops_more: boolean, } | { "type": "left_to_user", advice: Array<Block>, } | { "type": "failed", why: string, };
export type Words = { "type": "text", text: string, } | { "type": "tasks", tasks: Array<TaskId>, };
export type WorkAdvice = {
/**
 * The version that it is about. The page can still show an older one.
 */
commit: string, advice: Advice, };
export type WorkingIdea = { id: IdeaId,
/**
 * What its agent does, in a few words such as "writes".
 */
words: string, };
export type Writing = {
/**
 * How many blocks of what the page has stay. The others are replaced by `blocks`.
 */
keep: number, blocks: Array<Block>, };

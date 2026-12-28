Earlier this year, I tried making an orchestrator for coding agents, in ~/Projects/orquestra

I was new with coding agents, and I didn't have enough experience.

Now, I'm thinking that we should maybe try again.

"worker" in this context is a coding agent that has the role of a software developer, which performs work, coding or research.
"planner" in this context is a coding agent that has the role of a scrum master, which performs planning and writes specifications.

I'm thinking we should run the orchestrator (project name: choreographer) per project.

So, if I'm working with a project, I would go to that directory and I would write `choreographer`, and then I would get a TUI.
The project directory would be the project id, and we would start things in a daemon or something, so that we don't stop the agents work just because the TUI stops.
If there is no TUI running, it shouldn't start new work, but be in paused mode.
It should be possible to stop and resume work though, and exit in a way so that it stops everything related to that project.

We need a way to configure how many workers we can have running at the same time, per project in `choreographer.toml`, but also globally.
And if we run `choreographer` in different projects, the global daemon should have a way to plan which projects can start tasks, so that they all get to work fairly.

How I usually work in new projects, is that me and an agent writes a PLAN.md, with milestones and nested lists with checkboxes.
Then we follow that plan, and we make updates to it along the way.
This works really well for working with 1 agent. But a lot of tasks can be done in parallel.

So, I'm thinking we should have a DAG of tasks instead.
We could assign each task to a milestone, we would be able to visualize this graph.
Tasks would have dependencies so we know when we can start then.

We would describe what has to be done to the Planner. Maybe in the future we could point it to GitHub Issues or Linear, and it could create tasks from that.

Whenever work can be started, the planner would see which tasks can be developed in parallel, and start agents to work on them.
The planner should write a specification for each task with the context that is needed for that task.
If the planner finds related tasks that can be done together, then it should get a worker to start on all three tasks.

The workers should work in worktrees for now, but in the future we should probably be able to run agents in containers, or on https://fly.io/sprites/
We're gonna have to solve it so that directories with dependencies are shared. I don't know if we can do that in a `choreographer.toml` file?

If a worker needs input from a human, it should report back to the planner, and a human should be notified somehow.
If a worker that does research comes with a decision that changes the plan, it should notify the planner, and the planner should update the plan.
If a worker finds something that needs to be adressed, it should notify the planner, and the planner should either update the plan or notify a human, or both.

When a worker finishes working, it's changes should be up for review.
Depending on the type of task, it should be either reviewed by a human or an agent.
For humans, we should have an UI similar to the github PR UI.. we could start with a diff view...
For agents, we might have an option in the future for configuring rules.

We probably want to use tree sitter for syntax highlighting at some stage.

We need to have a step for documentation too.
I don't know how that will work, and we don't need that initially.
But it would be good if we could keep track of the architecture and document quirks.

When we update the graph, we should only update/remove tasks that have not yet been processed.
I think we should probably also only soft-delete so that we can go back in history and see why the plan was changed etc,
and have some sort of transactional system, so that if a worker dies. 

We will also need to be able to see on the visualized graph which tasks are being worked on, and inspect what that worker is doing.

We should have support for both Claude and Codex. I mostly use Claude.

We might be able to use https://github.com/ataraxy-labs/weave for merging.

I'm leaning towards using Rust because they have some really good terminal libraries.
And we could use gpui and gpui-kit for the UI.

A downside with Rust is that compilation times are pretty slow.
I don't know if we can solve that in some clever way. Maybe by having separate crates?
And dependencies usually take a lot of disk space.

We should use sqlite for the database.

We don't need all features from the start.
The TUI and GUI can be pretty simple to begin with.

There's gonna be a few tricky things with daemons and subprocesses etc. That might be interesting.

I need you to replace this PLAN.md with a new plan based on it.
Write milestones and nested checkboxes.
Make the investigations you need.

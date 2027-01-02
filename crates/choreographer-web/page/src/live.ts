// The live connection to the server: one long response, in the format of server-sent events.
// `EventSource` cannot send the secret, so this reads it with `fetch`.

import { useEffect, useLayoutEffect, useMemo, useReducer, useState } from "preact/hooks";
import { NotPaired, request, send } from "./api";
import { Conversation } from "./conversation";
import type { Drafted } from "./drafted";
import { keep, keepLimits, keepWaiting, known, knownLimits } from "./known";
import { problemIn } from "./status";
import { colors } from "./theme";
import type { Architect } from "./to-architect";
import { tidy } from "./tidy";
import { type Source, waiting } from "./waiting";
import type {
  IdeaDecision,
  IdeaId,
  LimitWindow,
  ListedIdea,
  Live,
  OpenApproach,
  OpenFailure,
  OpenProposal,
  OpenQuestion,
  OpenReview,
  Overview,
  Project,
  ProjectId,
  Section,
  ToPage,
  WorkingIdea,
} from "./types";

export type Connection = "connecting" | "connected" | "lost" | "not_paired";

/** The server says something at least every 10 seconds, see `SIGN_OF_LIFE` in `server.rs`. */
const SILENCE = 25_000;
const LONGEST_WAIT = 5_000;

export type Board = Extract<ToPage, { type: "board" }>;

export type Decisions = Extract<ToPage, { type: "decisions" }>;

/** The newest of each part, because several messages can arrive before the page is drawn again. */
export type Heard = {
  /**
   * The newest message, except for the parts of a project that come on their own: they say nothing
   * about the connection. As long as there is none, everything else is only what this device has
   * seen before.
   */
  last?: ToPage;
  projects?: Project[];
  project?: Project;
  overview?: Overview;
  questions?: OpenQuestion[];
  proposals?: OpenProposal[];
  approaches?: OpenApproach[];
  reviews?: OpenReview[];
  failures?: OpenFailure[];
  sections?: Section[];
  /** Which task is where on the board. For a moment, it can have others than the sections. */
  board?: Board;
  /** Of the account. Until this connection has said them, they are what the device has seen last. */
  limits?: LimitWindow[];
  areLimitsNew?: boolean;
  architect?: Architect;
  /** In their order. */
  ideas?: ListedIdea[];
  /** What the agents of ideas do now. */
  ideaWork?: WorkingIdea[];
  /** What connected agents decided, in short. */
  decisions?: Decisions;
  /** Another one says that the graph has to be read again. */
  mark?: number;
};

function add(heard: Heard, message: ToPage | "nothing"): Heard {
  if (message === "nothing") {
    return { ...heard, last: undefined, limits: knownLimits(), areLimitsNew: false };
  }
  switch (message.type) {
    case "questions":
      return { ...heard, questions: message.questions };
    case "proposals":
      return { ...heard, proposals: message.proposals };
    case "approaches":
      return { ...heard, approaches: message.approaches };
    case "reviews":
      return { ...heard, reviews: message.reviews };
    case "failures":
      return { ...heard, failures: message.failures };
    case "tasks":
      return { ...heard, sections: message.sections };
    case "board":
      return { ...heard, board: message };
    case "decisions":
      return { ...heard, decisions: message };
    case "ideas":
      return { ...heard, ideas: message.ideas };
    case "idea_work":
      return { ...heard, ideaWork: message.working };
    case "architect":
      return { ...heard, architect: message };
    case "limits":
      return { ...heard, limits: message.windows, areLimitsNew: true };
    case "graph_mark":
      return { ...heard, mark: message.mark };
    case "projects":
      return { ...heard, last: message, projects: message.projects };
    case "project": {
      // Without one, the old one stays until the server has opened the project.
      const overview = message.overview ?? heard.overview;
      return { ...heard, last: message, project: message.project, overview };
    }
    default:
      return { ...heard, last: message };
  }
}

/**
 * What the server says about a project, or about the list of all, while `isShown`. Each `source` has a
 * connection of its own: the Inbox and the sheet with the projects have the list, and both can be
 * there beside a project.
 */
export function useLive(
  project: ProjectId | null,
  isShown: boolean,
  onNotPaired: () => void,
  source: Source,
): [Connection, Heard, Conversation] {
  const [connection, setConnection] = useState<Connection>("connecting");
  const [heard, hear] = useReducer(add, project, (project): Heard => ({ ...known(project), limits: knownLimits() }));
  const [conversation] = useState(() => new Conversation());
  // From now on it is only what was known last, also while a finger pulls it into view.
  useLayoutEffect(() => {
    setConnection("connecting");
    hear("nothing");
  }, [project, isShown]);
  useEffect(() => {
    if (!isShown) return;
    const onMessage = (message: ToPage) => {
      if (message.type === "conversation") conversation.hear(message);
      else if (message.type === "theme") colors.hear(project, message.theme);
      else if (message.type === "waiting") {
        waiting.hear(message, source);
        keepWaiting(message.projects);
      } else {
        if (message.type === "limits") keepLimits(message.windows);
        // What else fails for a project says nothing about the others.
        if (message.type === "no_daemon" || (project === null && problemIn(message))) waiting.setProblem(source, true);
        else if (message.type === "projects" || message.type === "project") waiting.setProblem(source, false);
        hear(message);
      }
    };
    waiting.open(source);
    const stop = connect({ project, idea: null }, onMessage, (connection) => {
      setConnection(connection);
      if (connection === "lost" || connection === "not_paired") waiting.lose(source);
      if (connection === "connecting") waiting.reconnect(source);
      if (connection === "not_paired") onNotPaired();
    });
    return () => {
      stop();
      waiting.close(source);
    };
  }, [project, isShown]);
  const { last } = heard;
  useEffect(() => {
    if (last?.type === "project" || last?.type === "projects") keep(project, heard);
  }, [heard]);
  return [connection, heard, conversation];
}

/** The conversation about an idea, as far as the page has heard it. */
export type IdeaTalk = {
  conversation: Conversation;
  /** The questions that wait for the user. Nothing until the server has said it, like the next two. */
  questions?: OpenQuestion[];
  decisions?: IdeaDecision[];
  drafted?: Drafted;
  /** Why the server cannot read it. It tries again. */
  problem?: string;
};

/**
 * What the server says about one idea, on a connection of its own while `isShown`. The project has to
 * be connected.
 */
export function useIdeaTalk(project: ProjectId, idea: IdeaId | undefined, isShown: boolean): IdeaTalk {
  const [talk, setTalk] = useState<IdeaTalk & { idea?: IdeaId }>(() => ({ conversation: new Conversation() }));
  // Nothing of another idea is there, not even for a moment.
  const now = useMemo(
    () => (talk.idea === idea ? talk : { idea, conversation: new Conversation() }),
    [talk, idea],
  );
  useEffect(() => {
    if (idea === undefined || !isShown) return;
    const { conversation } = now;
    const change = (change: Partial<IdeaTalk>) =>
      setTalk((last) => ({ ...(last.idea === idea ? last : { idea, conversation }), ...change }));
    // It has to stay the same one from now on.
    change({});
    return connect({ project, idea }, (message) => {
      if (message.type === "idea_questions") change({ questions: message.questions });
      else if (message.type === "idea_decisions") change({ decisions: message.decisions });
      else if (message.type === "idea_draft") change({ drafted: message });
      else if (message.type === "failed") change({ problem: message.message });
      else if (message.type === "conversation") {
        conversation.hear(message);
        change({ problem: undefined });
      }
    }, () => {});
  }, [project, idea, isShown]);
  return now;
}

/**
 * Stays connected until the device is not paired any more, or until the result is called. It begins
 * with connecting, and only says so when it does that again without having lost the connection.
 */
function connect(
  live: Live,
  onMessage: (message: ToPage) => void,
  onConnection: (connection: Connection) => void,
): () => void {
  const { project, idea } = live;
  let current = new AbortController();
  let isOver = false;
  let heard = 0;
  let wait = 1_000;
  let wake = () => {};
  /** It ends the connection itself to begin a new one at once. */
  let isAgain = false;

  const run = async () => {
    while (!isOver) {
      isAgain = false;
      current = new AbortController();
      heard = Date.now();
      try {
        if (await open()) {
          const response = await request("/api/live", {
            signal: current.signal,
            body: JSON.stringify(live),
          });
          if (isOver) return;
          onConnection("connected");
          wait = 1_000;
          await read(response, (message) => !isOver && onMessage(message), () => {
            heard = Date.now();
            // It says nothing about the project.
            if (idea === null) tidy.hear();
          });
          if (!isOver) onConnection("lost");
        }
      } catch (error) {
        if (isOver) return;
        if (error instanceof NotPaired) return end("not_paired");
        if (!isAgain) onConnection("lost");
      }
      if (isOver) return;
      if (isAgain) {
        onConnection("connecting");
        continue;
      }
      await new Promise<void>((resolve) => {
        wake = resolve;
        setTimeout(resolve, wait);
      });
      wait = Math.min(wait * 2, LONGEST_WAIT);
    }
  };

  /** Every time, because the server forgets its open projects when it ends. */
  const open = async (): Promise<boolean> => {
    // The connection for the project opens it.
    if (project === null || idea !== null) return true;
    const answer = await send({ type: "open_project", project });
    if (isOver) return false;
    onConnection("connected");
    onMessage(answer);
    // Perhaps the project is gone. Then nothing of it is kept.
    if (answer.type === "failed") {
      const list = await send({ type: "list_projects" });
      if (list.type === "projects") keep(null, list);
    }
    return answer.type === "project";
  };

  const again = () => {
    wait = 1_000;
    isAgain = true;
    current.abort();
    wake();
  };
  const watch = () => {
    if (Date.now() - heard > SILENCE) current.abort();
  };
  // A phone that was asleep often does not notice that its connection is gone.
  const onVisible = async () => {
    if (document.visibilityState !== "visible") return;
    if (Date.now() - heard > SILENCE / 2) return again();
    try {
      const message = await send({ type: "list_projects" });
      // For a project, this may be older than what the live connection says.
      if (!isOver && project === null) onMessage(message);
    } catch {
      again();
    }
  };
  const timer = setInterval(watch, 5_000);
  document.addEventListener("visibilitychange", onVisible);
  window.addEventListener("online", again);

  const stop = () => {
    isOver = true;
    clearInterval(timer);
    document.removeEventListener("visibilitychange", onVisible);
    window.removeEventListener("online", again);
    current.abort();
    wake();
  };
  const end = (connection: Connection) => {
    stop();
    onConnection(connection);
  };
  void run();
  return stop;
}

async function read(
  response: Response,
  onMessage: (message: ToPage) => void,
  onHeard: () => void,
): Promise<void> {
  const reader = response.body!.pipeThrough(new TextDecoderStream()).getReader();
  let rest = "";
  for (;;) {
    const { done, value } = await reader.read();
    if (done) return;
    onHeard();
    const parts = (rest + value).split("\n\n");
    rest = parts.pop() ?? "";
    for (const part of parts) {
      // Everything else is only a sign of life.
      if (part.startsWith("data: ")) onMessage(JSON.parse(part.slice("data: ".length)));
    }
  }
}

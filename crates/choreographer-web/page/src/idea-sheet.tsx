// What an idea has beside its conversation: its open questions, what was decided, its draft, and the
// tasks that came from it. A row below its title says how much there is, and leads to this sheet.

import { Fragment } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import * as boxes from "./boxes.module.css";
import { type SheetProps, useDecision } from "./decision";
import { changeOf, type Drafted, removedFrom, type SeenDraft } from "./drafted";
import { decidingSince, decidingWords } from "./handed-over";
import * as headings from "./headings.module.css";
import * as styles from "./idea-sheet.module.css";
import * as keys from "./keys.module.css";
import { PageLink } from "./links";
import type { IdeaTalk } from "./live";
import { Markdown } from "./markdown";
import { Problem } from "./notice";
import type { IdeaPart, Route } from "./route";
import { Sheet } from "./sheet";
import { COLORS } from "./status";
import type { After, DraftPart, FromPage, IdeaDecision, IdeaId, ListedIdea, OpenQuestion, PlannedTask, Project } from "./types";

const tasksIn = (count: number) => (count === 1 ? "1 task" : `${count} tasks`);
const countIn = (parts: DraftPart[]) => parts.filter(({ number }) => number !== null).length;

/** Whether it waits for the user, and not for the architect. */
const needsAnswer = ({ architect }: OpenQuestion) => decidingSince(architect) === undefined;

/** The row below the title. `place` is the idea. */
export function PartLinks({ place, talk }: { place: Route; talk: IdeaTalk }) {
  const { questions = [], decisions = [], drafted } = talk;
  const [first] = questions;
  const { draft, planned = [] } = drafted ?? {};
  const all = { ...place, part: "all" } as const;
  return (
    <nav class={styles.parts} aria-label={texts.ideas.parts.web}>
      {first && (
        <PageLink
          class={`${styles.link} ${questions.some(needsAnswer) ? styles.asks : ""}`}
          to={questions.length === 1 ? { ...place, question: { work: null, id: first.id } } : all}
        >
          Questions {questions.length}
        </PageLink>
      )}
      <PageLink class={styles.link} to={all}>Decisions {decisions.length}</PageLink>
      {draft && <PageLink class={styles.link} to={{ ...place, part: "draft" }}>Draft {countIn(draft.parts)}</PageLink>}
      {!draft && planned.length > 0 && (
        <PageLink class={styles.link} to={{ ...place, part: "draft" }}>In the plan {planned.length}</PageLink>
      )}
    </nav>
  );
}

/** What the user is asked before it happens, in the words of the TUI. */
type Asking = "rest" | "plan" | "close";

/** A second tap by accident must not reach the button that decides. */
const TOO_SOON = 500;

type Props = SheetProps & {
  /** The idea, without the sheet. */
  place: Route & { idea: IdeaId };
  /** What the user wants to see first. */
  part: IdeaPart;
  /** Nothing if it is not in the project. */
  idea: ListedIdea | undefined;
  talk: IdeaTalk;
  /** What the draft is compared with. */
  seen: SeenDraft | undefined;
  /** The user has left the rest to the agent. */
  onTold: () => void;
};

export function IdeaSheet(props: Props) {
  const { frame, project, place, part, idea, talk, seen, onTold } = props;
  const { questions = [], decisions = [], drafted } = talk;
  const isCurrent = props.isCurrent && !!drafted;
  const isOpen = !!idea && idea.status !== "closed" && idea.status !== "planned";
  const { isSending, isOver, canSend, notice, problem, send } = useDecision({ ...props, isCurrent }, isOpen, {
    stopped: texts.ideas.stopped_deciding.web,
    over: !idea
      ? texts.ideas.not_in_project.web
      : idea.status === "planned"
        ? texts.ideas.is_planned
        : texts.ideas.is_closed,
    noAnswer: texts.ideas.no_answer.web,
  });

  const draft = drafted?.draft;
  // The draft that the user has had the time to read.
  const [read, setRead] = useState(draft?.mark);
  useEffect(() => {
    if (read === undefined) setRead(draft?.mark);
  }, [draft?.mark]);
  const hasChanged = !!draft && read !== undefined && read !== draft.mark;
  const fits = !!draft && draft.misfit === null;
  const canPlan = fits && !hasChanged;

  const [asked, setAsked] = useState<{ what: Asking; at: number }>();
  // The question is about what was on the screen.
  const asking = asked?.what === "plan" && !canPlan ? undefined : asked?.what;
  useEffect(() => {
    if (asked?.what === "plan" && !canPlan) setAsked(undefined);
  }, [canPlan]);
  const ask = (what: Asking) => setAsked({ what, at: Date.now() });

  const content = useRef<HTMLDivElement>(null);
  const start = useRef<HTMLElement>(null);
  const isThere = useRef(part !== "draft");
  useLayoutEffect(() => {
    if (isThere.current || !start.current) return;
    isThere.current = true;
    // Otherwise the user has come back to where they were.
    if (content.current?.scrollTop === 0) start.current.scrollIntoView();
  }, [drafted]);

  const { idea: id } = place;
  const decide = (what: Asking) => {
    const about = { type: "idea", id, has_draft: true } as const;
    const own = { project: project.id, idea: id };
    setAsked(undefined);
    if (what === "plan") {
      if (draft) void send(about, "Planned", { type: "plan_idea", ...own, draft: draft.mark }, () => {});
      return;
    }
    const request: FromPage = { type: what === "rest" ? "decide_rest" : "close_idea", ...own };
    if (what === "rest") onTold();
    void send(undefined, "", request, () => {});
  };

  const questionsOf: Record<Asking, [text: string, no: string, yes: string]> = {
    rest: [
      texts.questions.decide_rest,
      texts.questions.no_go_on,
      texts.questions.yes_decide_rest,
    ],
    plan: [
      `Put this draft into the plan? This ends the discussion: it adds ${tasksIn(countIn(draft?.parts ?? []))} to the plan and closes questions that are still open. Then the planner prepares the tasks.`,
      texts.questions.no_go_on,
      texts.questions.yes_plan_idea,
    ],
    close: [texts.questions.close_idea, texts.questions.no_keep_open, texts.questions.yes_close_idea],
  };
  const [text, no, yes] = asking ? questionsOf[asking] : [];
  const why = !isCurrent
    ? texts.deciding.not_connected.web
    : notice || (hasChanged ? texts.notices.draft_changed.web : "");
  const buttons = asked && asking ? (
    <>
      <p key="ask" role="alert">{text}</p>
      <button key="no" class={keys.key} type="button" onClick={() => setAsked(undefined)}>{no}</button>
      <button
        key="yes"
        class={keys.go}
        type="button"
        disabled={!canSend}
        onClick={() => Date.now() - asked.at > TOO_SOON && decide(asking)}
      >
        {yes}
      </button>
    </>
  ) : (
    <>
      {hasChanged ? (
        <button
          key="again"
          class={keys.key}
          type="button"
          onClick={() => {
            setRead(draft?.mark);
            start.current?.scrollIntoView();
          }}
        >
          {texts.buttons.read_again.web}
        </button>
      ) : (
        <button key="rest" class={keys.key} type="button" disabled={!canSend} onClick={() => ask("rest")}>
          {isSending ? texts.buttons.sending.web : texts.ideas.decide_rest_button.web}
        </button>
      )}
      {fits && (
        <button key="plan" class={keys.go} type="button" disabled={!canSend || !canPlan} onClick={() => ask("plan")}>
          {texts.ideas.accept_button}
        </button>
      )}
    </>
  );
  const actions = (
    <>
      <p key="problem" class={`can-select ${COLORS.bad}`} role="alert">{problem}</p>
      <p key="why" class={hasChanged && isCurrent ? COLORS.warning : COLORS.quiet} role="status">{why}</p>
      {!isOver && buttons}
    </>
  );
  return (
    <Sheet frame={frame} icon="idea" name={texts.ideas.sheet_title.web} actions={actions} content={content} isPlaceKept>
      <h1 class={headings.title}>{idea?.title ?? texts.ideas.unnamed.web}</h1>
      {questions.length > 0 && <Questions {...{ project, place, questions }} />}
      {drafted
        ? <Decisions decisions={decisions} />
        : <p class={COLORS.quiet}>{talk.problem ?? texts.ideas.not_here.web}</p>}
      {drafted && <Draft place={place} drafted={drafted} seen={seen} start={start} />}
      {isOpen && (
        <button class={`${keys.key} ${styles.close}`} type="button" disabled={!canSend} onClick={() => ask("close")}>
          {texts.ideas.close_button.web}
        </button>
      )}
    </Sheet>
  );
}

function Questions({ project, place, questions }: { project: Project; place: Route; questions: OpenQuestion[] }) {
  return (
    <section class={headings.part}>
      <h2 class={headings.section}>Open questions {questions.length}</h2>
      {questions.map((question) => (
        <div key={question.id} class={boxes.box}>
          {question.parts.map((part, index) => <Markdown key={index} blocks={part.text} />)}
          <PageLink
            class={`${styles.answer} ${needsAnswer(question) ? "" : styles.deciding}`}
            to={{ ...place, question: { work: null, id: question.id } }}
          >
            {needsAnswer(question) ? texts.ideas.answer_button : decidingWords(project)}
          </PageLink>
        </div>
      ))}
    </section>
  );
}

function Decisions({ decisions }: { decisions: IdeaDecision[] }) {
  return (
    <section class={headings.part}>
      <h2 class={headings.section}>Decisions {decisions.length > 0 && decisions.length}</h2>
      {decisions.length === 0 && <p class={COLORS.quiet}>{texts.ideas.no_decisions.web}</p>}
      <ul>
        {decisions.map(({ text, who }, index) => (
          <li key={index} class={styles.decision}>
            <span class={`${styles.tick} ${COLORS.good}`}>✓</span>
            <Markdown blocks={text} />
            <p class={styles.small}>({who})</p>
          </li>
        ))}
      </ul>
    </section>
  );
}

type DraftProps = {
  place: Route;
  drafted: Drafted;
  seen: SeenDraft | undefined;
  start: { current: HTMLElement | null };
};

function Draft({ place, drafted: { draft, planned }, seen, start }: DraftProps) {
  const removed = draft && seen ? removedFrom(draft.parts, seen) : [];
  return (
    <>
      {draft && (
        <section ref={start} class={headings.part}>
          <h2 class={headings.section}>Draft: {tasksIn(countIn(draft.parts))}</h2>
          {draft.misfit !== null && (
            <div class={styles.misfit}><Problem role="alert">
              <p>It does not fit the plan any more: {draft.misfit}.</p>
              <p>{texts.ideas.ask_for_new_draft}</p>
            </Problem></div>
          )}
          <ul>
            {draft.parts.map((part) => (
              <Part key={part.key} place={place} part={part} change={seen && changeOf(part, seen)} />
            ))}
            {removed.map((title, index) => (
              <li key={`removed ${index}`} class={`${boxes.box} ${styles.task} ${styles.gone}`}>
                <span class={`${styles.number} ${COLORS.bad}`}>–</span>
                <h3 class={headings.item}>{title} <span class={`${styles.mark} ${COLORS.bad}`}>(removed)</span></h3>
              </li>
            ))}
          </ul>
        </section>
      )}
      {planned.length > 0 && (
        <section ref={draft ? undefined : start} class={headings.part}>
          <h2 class={headings.section}>In the plan: {tasksIn(planned.length)}</h2>
          <ul>{planned.map((one) => <Planned key={one.task} place={place} {...one} />)}</ul>
        </section>
      )}
    </>
  );
}

function Planned({ place, task, title }: PlannedTask & { place: Route }) {
  return (
    <li>
      <PageLink class={`${boxes.row} ${boxes.opens} ${styles.planned}`} to={{ ...place, task }}><b>#{task}</b> <span>{title}</span></PageLink>
    </li>
  );
}

type PartProps = { place: Route; part: DraftPart; change: "new" | "changed" | undefined };

function Part({ place, part, change }: PartProps) {
  const { number, title, milestone, after, text } = part;
  return (
    <li class={`${boxes.box} ${number === null ? "" : styles.task}`}>
      {number !== null && <span class={styles.number}>{number}</span>}
      <h3 class={headings.item}>
        {number === null && "Milestone: "}{title}
        {change && (
          <>
            {" "}
            <span class={`${styles.mark} ${change === "new" ? COLORS.good : styles.changed}`}>({change})</span>
          </>
        )}
      </h3>
      {milestone !== null && <p class={styles.small}>in {milestone}</p>}
      {after.length > 0 && (
        <p class={styles.small}>
          after{" "}
          {after.map((one, index) => (
            <Fragment key={index}>
              {index > 0 && (index === after.length - 1 ? " and " : ", ")}
              <Reference place={place} to={one} />
            </Fragment>
          ))}
        </p>
      )}
      <div class={styles.text}><Markdown blocks={text} /></div>
    </li>
  );
}

function Reference({ place, to }: { place: Route; to: After }) {
  switch (to.type) {
    case "draft":
      return <>{to.number}</>;
    case "plan":
      return (
        <PageLink class={styles.reference} to={{ ...place, task: to.task }} label={`Task ${to.task} of the plan`}>
          #{to.task}
        </PageLink>
      );
    case "missing":
      return <>a task that does not exist</>;
  }
}

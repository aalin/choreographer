// The Inbox: everything that waits for the user, in all projects that the server has open. It only
// reads what the server says about them, and opens none by itself, because that can start work.

import { useEffect, useMemo, useRef, useState } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
import { BarRow } from "./bar";
import { useCovered } from "./covered";
import { type Card, waitsForUser } from "./decided";
import { ElapsedTime } from "./elapsed";
import { decidingWords } from "./handed-over";
import { topOf, useTop } from "./header";
import { inInbox, sheetOf } from "./history";
import { SIGNS, TickIcon } from "./icons";
import * as styles from "./inbox.module.css";
import { useKeptScroll } from "./kept";
import * as keys from "./keys.module.css";
import { keepScope, known, knownScope, type Scope } from "./known";
import { PageLink } from "./links";
import { useLive } from "./live";
import { useLooksOld } from "./looks-old";
import { TaskNumbers } from "./number";
import { type Route, type ViewName } from "./route";
import { CardShape } from "./shapes";
import * as states from "./states.module.css";
import { COLORS, nameOf, problemIn, status } from "./status";
import { tidy } from "./tidy";
import type { Project, ProjectId, Waiting } from "./types";
import * as views from "./views.module.css";
import { waiting } from "./waiting";

const PROJECTS: Route = { projects: true };

type Props = {
  /** Whether the user is there. Otherwise it shows what was known last. */
  isShown: boolean;
  /** The project that the stops lead to, if there is one. */
  current: ProjectId | undefined;
  /** What waits, and what the user has just decided. */
  cards: Card[];
  /** How the plan of a project is shown, which goes on below all that opens here. */
  viewOf: (project: ProjectId) => ViewName | undefined;
  /** The project that the user has just opened here, until the server has it. */
  opening: ProjectId | undefined;
  /** Why that did not work. */
  problem: string;
  /** The server has just said which projects there are. */
  onList: (projects: Project[]) => void;
  onNotPaired: () => void;
};

export function Inbox({ isShown, current, cards, viewOf, opening, problem, onList, onNotPaired }: Props) {
  const [connection, heard] = useLive(null, isShown, onNotPaired, "inbox");
  const { projects, last, limits, areLimitsNew } = heard;
  useEffect(() => {
    if (last?.type === "projects") onList(last.projects);
  }, [last]);
  const page = useRef<HTMLElement>(null);
  const title = useRef<HTMLElement>(null);
  useCovered({ page, title });
  useKeptScroll(page, "inbox");
  const [chosen, setChosen] = useState(knownScope);
  const choose = (scope: Scope) => {
    keepScope(scope);
    setChosen(scope);
  };

  const now = status(connection, heard);
  const project = projects?.find(({ id }) => id === current);
  const scope = project ? chosen : "all";
  // Without the daemon, no project is open. What waited before is still more than nothing.
  const isLost = !!last && !!problemIn(last);
  const isCurrent = waiting.isCurrent && !isLost;
  const isOld = waiting.isOld || isLost;
  const areLimitsOld = useLooksOld(now, isShown, !!areLimitsNew);
  const kept = useRef<{ open: Waiting[]; cards: Card[] }>(undefined);
  if (waiting.projects && !(isLost && kept.current)) kept.current = { open: waiting.projects, cards };
  const open = kept.current?.open.filter((one) => scope === "all" || one.project === current);
  const all = kept.current?.cards ?? [];
  const own = all.filter((card) => card.project === current);
  const shown = scope === "all" ? all : own;

  const seen = isShown && isCurrent ? open?.map((one) => one.project) ?? [] : [];
  useEffect(() => {
    tidy.show(seen);
    return () => tidy.show([]);
  }, [seen.join()]);

  // The header stays as it is until the list is there.
  const isListed = !!projects;
  const before = useMemo(() => (isListed || current === undefined ? undefined : known(current).project), [isListed, current, isShown]);
  useTop("inbox", {
    ...(current === undefined
      ? { title: texts.projects.title.web, state: projects ? countOf(projects) : now[1], status: now }
      : topOf(project ?? before, now)),
    limits,
    areLimitsOld,
  });
  return (
    <main ref={page} class={styles.page} aria-label={texts.places.inbox.web}>
      <BarRow bar={title}>
        {project && (
          <div class={views.switch} role="group" aria-label={texts.inbox.what_it_shows.web}>
            <ScopeButton name={texts.inbox.all_projects_button.web} cards={all} isChosen={scope === "all"} onChoose={() => choose("all")} />
            <ScopeButton name={nameOf(project)} cards={own} isChosen={scope === "current"} onChoose={() => choose("current")} />
          </div>
        )}
      </BarRow>
      <p class={`can-select ${styles.problem} ${COLORS.bad}`} role="alert">{problem}</p>
      <div class={`${styles.content} ${isOld ? states.old : ""}`}>
        {shown.length > 0 ? <Cards cards={shown} projects={projects} viewOf={viewOf} /> : <Nothing {...nothing()} />}
      </div>
    </main>
  );

  function nothing(): NothingProps {
    if (projects?.length === 0) return { title: texts.projects.empty.web, text: texts.projects.how_to_open.web };
    if (!open) return isLost ? {} : { isUnknown: true };
    if (opening !== undefined && opening === current) return { title: `Opening ${project ? nameOf(project) : "the project"}...` };
    if (current !== undefined && open.length > 0) {
      return { title: texts.inbox.empty.web, text: scope === "all" ? texts.inbox.empty_in_all.web : `Nothing waits in ${nameOf(project!)}.`, isGood: true };
    }
    // It is not known what waits, so this must not say that nothing does.
    const isOnlyOther = scope === "current" && waiting.projects?.length !== 0;
    return {
      title: isOnlyOther ? `${nameOf(project!)} is not open.` : open.length > 0 ? texts.inbox.not_open_here.web : texts.inbox.none_open.web,
      text: project?.state === "stopped"
        ? `${nameOf(project)} is stopped. Start it, or choose another project, to see what needs you.`
        : texts.inbox.choose_project.web,
      hasButton: true,
    };
  }
}

const countOf = ({ length }: Project[]) => `${length} ${length === 1 ? "project" : "projects"}`;

type ScopeProps = { name: string; cards: Card[]; isChosen: boolean; onChoose: () => void };

function ScopeButton({ name, cards, isChosen, onChoose }: ScopeProps) {
  const count = cards.filter(waitsForUser).length;
  return (
    <button class={`${views.link} ${styles.scope}`} type="button" aria-pressed={isChosen} onClick={onChoose}>
      <span>{name}</span>{count > 0 && <b>{count}</b>}
    </button>
  );
}

type NothingProps = {
  title?: string;
  text?: string;
  /** Nothing waits for certain. */
  isGood?: boolean;
  /** The server will say it. */
  isUnknown?: boolean;
  /** To the sheet with the projects. */
  hasButton?: boolean;
};

function Nothing({ title, text, isGood, isUnknown, hasButton }: NothingProps) {
  if (isUnknown) return <div class={styles.shape} aria-hidden="true"><CardShape /><CardShape /></div>;
  if (!title) return null;
  return (
    <div class={styles.nothing}>
      <h2 class={isGood ? COLORS.good : undefined}>{isGood && <TickIcon />}{title}</h2>
      {text && <p class={COLORS.quiet}>{text}</p>}
      {hasButton && <PageLink class={keys.key} to={PROJECTS}>{texts.inbox.show_projects_button.web}</PageLink>}
    </div>
  );
}

function Cards({ cards, projects, viewOf }: Pick<Props, "cards" | "viewOf"> & { projects: Project[] | undefined }) {
  const routeTo = ({ project, need, wasHanded }: Card): Route | undefined => {
    // There is the decision, with its reason.
    if (wasHanded) return { project, isPlanner: true, view: viewOf(project) };
    const sheet = sheetOf(project, need);
    return sheet && { ...inInbox(sheet), view: viewOf(project) };
  };
  return (
    <>
      <ul>
        {cards.map((card) => (
          <NeedCard
            key={card.key}
            card={card}
            to={routeTo(card)}
            project={projects?.find(({ id }) => id === card.project)}
          />
        ))}
      </ul>
      {cards.some((card) => !routeTo(card)) && <p class={styles.hint}>{texts.inbox.decide_in_tui.web}</p>}
    </>
  );
}

function NeedCard({ card, to, project }: { card: Card; to: Route | undefined; project: Project | undefined }) {
  const { need, name, result, isLeaving, architectSince, wasHanded } = card;
  const item = useRef<HTMLLIElement>(null);
  const isDecided = result !== undefined;
  const isDeciding = architectSince !== undefined;
  const since = isDeciding ? architectSince : need.since;
  const leads = to && (!isDecided || wasHanded);
  useEffect(() => {
    if (isDecided) item.current?.scrollIntoView({ block: "nearest" });
  }, [isDecided]);
  const [, KindIcon] = SIGNS[need.icon];
  const content = (
    <>
      <p class={styles.kind}>
        {isDecided ? <TickIcon /> : <KindIcon />}
        <span class={styles.words}>{isDecided ? result : isDeciding ? decidingWords(project) : need.words} · {name}</span>
        {!isDecided && <ElapsedTime time={since === null ? null : { type: "since", at: since }} />}
      </p>
      {/* A note about the project is often an error. */}
      <h2 class={need.about ? undefined : "can-select"}><TaskNumbers tasks={need.tasks} />{need.title}</h2>
    </>
  );
  const look = `${styles.card} ${leads ? styles.open : ""} ${isDecided ? styles.decided : isDeciding ? styles.deciding : ""}`;
  return (
    <li ref={item} class={`${styles.item} ${isLeaving ? styles.leaving : ""}`}>
      {leads
        ? <PageLink class={look} to={to}>{content}</PageLink>
        : <div class={look} role={isDecided ? "status" : undefined}>{content}</div>}
    </li>
  );
}

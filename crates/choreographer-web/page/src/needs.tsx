import { PageLink } from "./links";
import * as styles from "./needs.module.css";
import type { Route } from "./route";
import { COLORS, colorOf } from "./status";
import type { Need, ProjectId } from "./types";

/** What waits for the user. */
export function Needs({ project, needs }: { project: ProjectId; needs: Need[] }) {
  const hasOther = needs.some((need) => need.about && !pageOf(project, need));
  return (
    <section class={styles.needs}>
      <h2>NEEDS YOU{needs.length > 0 && ` ${needs.length}`}</h2>
      {needs.length === 0 && <p class={COLORS.quiet}>Nothing right now.</p>}
      <ul class={styles.list}>
        {needs.map((need) => <NeedItem key={keyOf(need)} need={need} to={pageOf(project, need)} />)}
      </ul>
      {hasOther && (
        <p class={COLORS.quiet}>For now, you decide about those without › in the TUI on your computer.</p>
      )}
    </section>
  );
}

function NeedItem({ need, to }: { need: Need; to: Route | undefined }) {
  const content = (
    <>
      <p class={`${styles.kind} ${colorOf(need.symbol)}`}>{need.symbol} {need.words}</p>
      <p class={styles.title}>{need.title}</p>
    </>
  );
  if (!to) return <li class={styles.need}>{content}</li>;
  return <li><PageLink class={styles.open} to={to}>{content}</PageLink></li>;
}

/** Where the user decides about this, if the page can do that. */
function pageOf(project: ProjectId, { about }: Need): Route | undefined {
  if (about?.type !== "question") return undefined;
  return { project, question: { work: about.work, id: about.id } };
}

/** An idea can be there twice, with questions and with a draft. */
function keyOf({ words, about }: Need): string {
  if (!about) return words;
  const work = about.type === "question" ? about.work : "";
  return `${words} ${about.type} ${work} ${about.id}`;
}

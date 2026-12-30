import { Disc } from "./disc";
import * as styles from "./now.module.css";
import { COLORS, colorOf } from "./status";
import type { Agent } from "./types";

/** The agents that run, and what they do. */
export function Now({ agents }: { agents: Agent[] }) {
  return (
    <section>
      <h2 class={styles.title}>NOW</h2>
      {agents.length === 0 && <p class={`${styles.none} ${COLORS.quiet}`}>Nothing runs.</p>}
      <ul>
        {agents.map((agent) => (
          <li key={agent.work ?? "planner"} class={styles.agent}>
            <Disc symbol={agent.symbol} />
            <div>
              <b>{agent.name}</b>
              <p class={`${styles.does} ${colorOf(agent.symbol)}`}>{agent.does}</p>
            </div>
          </li>
        ))}
      </ul>
    </section>
  );
}

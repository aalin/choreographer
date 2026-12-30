import * as styles from "./now.module.css";
import { COLORS, colorOf } from "./status";
import type { Agent } from "./types";

/** The agents that run, and what they do. */
export function Now({ agents }: { agents: Agent[] }) {
  return (
    <section class={styles.now}>
      <h2>NOW</h2>
      {agents.length === 0 && <p class={COLORS.quiet}>Nothing runs.</p>}
      <ul class={styles.list}>
        {agents.map((agent) => (
          <li key={agent.work ?? "planner"} class={styles.agent}>
            <span class={colorOf(agent.symbol)}>{agent.symbol}</span>
            <div>
              <p class={styles.name}>{agent.name}</p>
              <p class={styles.does}>{agent.does}</p>
            </div>
          </li>
        ))}
      </ul>
    </section>
  );
}

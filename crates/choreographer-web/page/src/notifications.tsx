import { useEffect } from "preact/hooks";
import * as keys from "./keys.module.css";
import * as styles from "./notifications.module.css";
import { push } from "./push";
import { COLORS } from "./status";
import { useStore } from "./store";

/** Turns the notifications of this device on and off. */
export function NotificationSwitch({ isConnected }: { isConnected: boolean }) {
  useStore(push);
  useEffect(() => {
    if (isConnected) push.check();
  }, [isConnected]);
  const { impossible, server, doing, problem } = push;
  const isOn = !impossible && push.isOn;
  const isWaiting = server?.test.type === "waiting";
  const [color, text] = words();
  return (
    <section class={styles.box} aria-label="Notifications">
      {/* All of it is the switch, so that it is easy to hit. */}
      <button
        class={styles.switch}
        type="button"
        role="switch"
        aria-checked={isOn}
        disabled={!!impossible || !!doing || !isConnected}
        onClick={() => (isOn ? push.turnOff() : push.turnOn())}
      >
        <span>Notifications</span>
        <span class={styles.track} aria-hidden="true"><span class={styles.knob} /></span>
      </button>
      <p class={`can-select ${styles.text} ${color}`} role="status">{text}</p>
      {isOn && doing !== "off" && (
        <div class={styles.test}>
          <button
            class={`${keys.key} ${styles.button}`}
            type="button"
            disabled={!!doing || isWaiting || !isConnected}
            onClick={() => push.testLater()}
          >
            Send a test in 10 seconds
          </button>
          <p class={COLORS.quiet}>Lock your phone after you tap.</p>
        </div>
      )}
    </section>
  );

  function words(): [color: string, text: string] {
    if (impossible) return [COLORS.quiet, impossible];
    if (doing === "on") return [COLORS.quiet, "Turning on..."];
    if (doing === "off") return [COLORS.quiet, "Turning off..."];
    if (problem) return [COLORS.bad, problem];
    if (push.refusal) return [COLORS.bad, push.refusal];
    if (!server) return [COLORS.quiet, "The page asks the server whether they are on."];
    switch (server.test.type) {
      case "ended":
        return [COLORS.bad, "The subscription has ended. Turn it on again."];
      case "failed":
        return [COLORS.bad, server.test.message];
      case "waiting":
        return [COLORS.quiet, "The test is sent in a few seconds. Lock your phone now."];
      case "accepted":
        return [
          COLORS.quiet,
          "The push service accepted the test. If nothing arrives, look at the notification settings of your phone and browser.",
        ];
      default:
        return [
          COLORS.quiet,
          isOn
            ? "On for this device. Only projects that you opened since `choreographer web` was started send any."
            : "Get a notification on this device when something needs you. Only projects that you opened since `choreographer web` was started send any.",
        ];
    }
  }
}

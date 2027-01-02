import { useEffect } from "preact/hooks";
import texts from "../../../choreographer-texts/texts.json";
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
    <section class={styles.box} aria-label={texts.notification_settings.title.web}>
      {/* All of it is the switch, so that it is easy to hit. */}
      <button
        class={styles.switch}
        type="button"
        role="switch"
        aria-checked={isOn}
        disabled={!!impossible || !!doing || !isConnected}
        onClick={() => (isOn ? push.turnOff() : push.turnOn())}
      >
        <span>{texts.notification_settings.title.web}</span>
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
            {texts.notification_settings.test_button.web}
          </button>
          <p class={COLORS.quiet}>{texts.notification_settings.about_test.web}</p>
        </div>
      )}
    </section>
  );

  function words(): [color: string, text: string] {
    if (impossible) return [COLORS.quiet, impossible];
    if (doing === "on") return [COLORS.quiet, texts.notification_settings.turning_on.web];
    if (doing === "off") return [COLORS.quiet, texts.notification_settings.turning_off.web];
    if (problem) return [COLORS.bad, problem];
    if (push.refusal) return [COLORS.bad, push.refusal];
    if (!server) return [COLORS.quiet, texts.notification_settings.asking_server.web];
    switch (server.test.type) {
      case "ended":
        return [COLORS.bad, texts.notification_settings.ended.web];
      case "failed":
        return [COLORS.bad, server.test.message];
      case "waiting":
        return [COLORS.quiet, texts.notification_settings.test_waits.web];
      case "accepted":
        return [
          COLORS.quiet,
          texts.notification_settings.test_accepted.web,
        ];
      default:
        return [
          COLORS.quiet,
          isOn
            ? texts.notification_settings.is_on.web
            : texts.notification_settings.is_off.web,
        ];
    }
  }
}

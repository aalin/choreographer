// Everything about an entry of the output, below its line.

import { FilesToRead } from "./changes";
import { Markdown } from "./markdown";
import * as styles from "./opened.module.css";
import { COLORS } from "./status";
import { Steps } from "./steps";
import type { Whole, WholeCall } from "./types";

export function WholeEntry({ whole, version }: { whole: Whole; version: number | undefined }) {
  return <div class={styles.whole}><Content whole={whole} version={version} /></div>;
}

function Content({ whole, version }: { whole: Whole; version: number | undefined }) {
  switch (whole.type) {
    case "text":
      return <Markdown blocks={whole.text} />;
    case "plain":
      return <p class={`can-select ${styles.text}`}>{whole.text}</p>;
    case "ended":
      return (
        <>
          {whole.error && <p class={`can-select ${styles.text} ${COLORS.bad}`}>{whole.error}</p>}
          {whole.denied.length > 0 && (
            <>
              <p>Not allowed:</p>
              {whole.denied.map((text, index) => <Box key={index} name="Not allowed" text={text} isWrapped />)}
            </>
          )}
        </>
      );
    case "call":
      return <Call call={whole} version={version} />;
  }
}

function Call({ call, version }: { call: WholeCall; version: number | undefined }) {
  const { target, summary, steps, maybe_others, files, more_files, start, left_out, end } = call;
  return (
    <>
      {target && <Box name="Used on" text={target} isWrapped />}
      {summary && <p class={`can-select ${styles.text}`}>{summary}</p>}
      {steps.length > 0 && <Steps steps={steps} />}
      {maybe_others && <p class={COLORS.quiet}>Another command may have changed these files</p>}
      {files.length > 0 && <div class={styles.files}><FilesToRead key={version} files={files} /></div>}
      {more_files > 0 && (
        <p class={COLORS.quiet}>{more_files} more {more_files === 1 ? "file" : "files"} changed</p>
      )}
      {start && <Box name="Output" text={start} />}
      {left_out > 0 && (
        <p class={COLORS.quiet}>
          … {left_out.toLocaleString("en")} {left_out === 1 ? "line is" : "lines are"} only in the files of the run
        </p>
      )}
      {end && <Box name={start ? "End of the output" : "Output"} text={end} />}
    </>
  );
}

/** Its wide lines scroll inside, if they are not wrapped. The keyboard can do that, too. */
const Box = ({ name, text, isWrapped }: { name: string; text: string; isWrapped?: boolean }) => (
  <pre class={`can-select ${styles.box} ${isWrapped ? styles.wrapped : ""}`} role="group" aria-label={name} tabIndex={0}>{text}</pre>
);

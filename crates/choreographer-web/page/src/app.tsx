import { render } from "preact";
import { useState } from "preact/hooks";
import { isPaired, pair } from "./api";
import { ProjectPage } from "./project";
import { Projects } from "./projects";
import { useRoute } from "./route";

function App() {
  const [paired, setPaired] = useState(isPaired);
  const project = useRoute();
  if (!paired) return <Pairing onPaired={() => setPaired(true)} />;
  const onNotPaired = () => setPaired(false);
  return project === null ? (
    <Projects onNotPaired={onNotPaired} />
  ) : (
    <ProjectPage key={project} id={project} onNotPaired={onNotPaired} />
  );
}

function Pairing({ onPaired }: { onPaired: () => void }) {
  const [code, setCode] = useState("");
  const [problem, setProblem] = useState("");
  const submit = async (event: Event) => {
    event.preventDefault();
    setProblem("");
    try {
      if (await pair(code)) return onPaired();
      setProblem("This code is wrong or not valid any more. Press enter in the terminal for a new one.");
    } catch {
      setProblem("The server cannot be reached.");
    }
  };
  return (
    <main>
      <h1>Choreographer</h1>
      <form onSubmit={submit}>
        <label for="code">
          Enter the code that <code>choreographer web</code> shows in the terminal.
        </label>
        <input
          id="code"
          value={code}
          onInput={(event) => setCode(event.currentTarget.value)}
          autocomplete="off"
          autocapitalize="characters"
          spellcheck={false}
          required
        />
        <button type="submit">Connect this device</button>
        <p class="bad" role="alert">{problem}</p>
      </form>
    </main>
  );
}

render(<App />, document.body);

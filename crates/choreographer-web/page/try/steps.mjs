// The steps of `bin/try-web`. They are only data: none of them can run code, open another address or
// choose where something is written. The help and the errors come from the same list.

/** What an element is, with the selector for those that do not say it themselves. */
export const ROLES = {
  button: "button, summary, input[type=button], input[type=submit]",
  link: "a[href]",
  tab: "",
  heading: "h1, h2, h3, h4, h5, h6",
  textbox: "textarea, input:not([type]), input[type=text], input[type=search], [contenteditable=true]",
  checkbox: "input[type=checkbox]",
  radio: "input[type=radio]",
  dialog: "dialog",
  navigation: "nav",
  region: "section[aria-label], section[aria-labelledby]",
  group: "fieldset",
  list: "ul, ol",
  listitem: "li",
  image: "img",
  tabpanel: "",
  status: "",
  alert: "",
};

const DIRECTIONS = ["left", "right", "up", "down"];

const KEYS = [
  "Enter", "Escape", "Tab", "Backspace", "Delete", "Space", "Home", "End", "PageUp", "PageDown",
  "ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown",
];
const MODIFIERS = ["Alt", "Control", "Meta", "Shift"];

/** The words of one line. */
class Words {
  constructor(line) {
    this.words = [];
    const word = /\s*(?:"((?:[^"\\]|\\.)*)"(?=\s|$)|([^\s"]+)(?=\s|$))/y;
    const text = line.trim();
    while (word.lastIndex < text.length) {
      const at = word.lastIndex;
      const found = word.exec(text);
      if (!found) throw new Error(`cannot read ${text.slice(at).trim()}: put a text into "...", and a " in it as \\"`);
      const [, quoted, bare] = found;
      const unescape = (_, char) => (char === "n" ? "\n" : char);
      this.words.push(quoted === undefined ? { bare } : { quoted: quoted.replace(/\\(.)/gs, unescape) });
    }
  }

  /** Takes the next word if it is this one. */
  takes(word) {
    if (this.words[0]?.bare !== word) return false;
    this.words.shift();
    return true;
  }

  oneOf(words, what) {
    const word = this.words.shift()?.bare;
    if (!words.includes(word)) throw new Error(`expected ${what}: ${words.join(", ")}`);
    return word;
  }

  isNumber() {
    return /^\d+$/.test(this.words[0]?.bare ?? "");
  }

  number(what, min, max) {
    const number = this.isNumber() ? Number(this.words.shift().bare) : NaN;
    if (!(number >= min && number <= max)) throw new Error(`expected ${what} from ${min} to ${max}`);
    return number;
  }

  text(what) {
    const text = this.words.shift()?.quoted;
    if (text === undefined) throw new Error(`expected ${what} in "..."`);
    return text;
  }

  element() {
    const element = this.description();
    if (this.takes("nth")) element.nth = this.number("a number", 1, 1000);
    return element;
  }

  description() {
    if (this.words[0]?.quoted !== undefined) return { text: this.words.shift().quoted };
    if (this.takes("css")) return { css: this.text("a selector") };
    const role = this.words.shift()?.bare;
    if (!Object.hasOwn(ROLES, role ?? "")) {
      throw new Error(`expected an element: "a text", css "a selector", or a role: ${Object.keys(ROLES).join(", ")}`);
    }
    return this.words[0]?.quoted === undefined ? { role } : { role, text: this.words.shift().quoted };
  }

  within(standard) {
    return this.takes("within") ? this.number("seconds", 1, 60) : standard;
  }
}

/** Each has its form, what it does, and how the rest of its line is read. */
export const STEPS = {
  open: {
    form: "open [PLACE]",
    about: 'Load the page, or a place in it, such as "#project=1&graph". The sample is project 1, and project 2 is almost empty.',
    read: (words) => {
      const place = words.words.length === 0 ? "/" : (words.words[0].quoted ?? words.words[0].bare);
      words.words.shift();
      if (place !== "/" && !/^\/?#[\w=&%./-]*$/.test(place)) {
        throw new Error('a place is / or begins with #, such as "#project=1&task=3"');
      }
      return { place: place.replace(/^\//, "") };
    },
  },
  reload: { form: "reload", about: "Load the page again.", read: () => ({}) },
  back: { form: "back", about: "Go back, as with the back gesture.", read: () => ({}) },
  tap: { form: "tap ELEMENT", about: "Tap it. Scrolls to it if necessary.", read: (words) => ({ element: words.element() }) },
  press: {
    form: "press ELEMENT [for MS]",
    about: "Press it for long, 800 ms if nothing else is said.",
    read: (words) => ({ element: words.element(), ms: words.takes("for") ? words.number("milliseconds", 1, 5000) : 800 }),
  },
  swipe: {
    form: "swipe left|right|up|down [DISTANCE [SPEED]] [on ELEMENT | from X Y]",
    about: "Move a finger, by half of the screen with 800 px/s if nothing else is said. Begins in the middle.",
    read: (words) => {
      const direction = words.oneOf(DIRECTIONS, "a direction");
      const distance = words.isNumber() ? words.number("a distance", 1, 5000) : undefined;
      const speed = words.isNumber() ? words.number("a speed", 10, 20000) : 800;
      if (words.takes("on")) return { direction, distance, speed, element: words.element() };
      if (!words.takes("from")) return { direction, distance, speed };
      return { direction, distance, speed, from: [words.number("X", 0, 5000), words.number("Y", 0, 5000)] };
    },
  },
  scroll: {
    form: "scroll to ELEMENT | scroll left|right|up|down DISTANCE [in ELEMENT]",
    about: "Scroll at once, without a finger. Without an element, what is in the middle of the screen.",
    read: (words) => {
      if (words.takes("to")) return { to: words.element() };
      const direction = words.oneOf(DIRECTIONS, "to, or a direction");
      const distance = words.number("a distance", 1, 100000);
      return { direction, distance, element: words.takes("in") ? words.element() : undefined };
    },
  },
  type: { form: 'type "TEXT"', about: "Write into the field that has the focus. \\n is a new line.", read: (words) => ({ text: words.text("a text") }) },
  key: {
    form: "key NAME",
    about: `A character or one of ${KEYS.join(", ")}, also with ${MODIFIERS.join("+, ")}+ in front.`,
    read: (words) => {
      const parts = (words.words.shift()?.bare ?? "").split(/\+(?=.)/);
      const key = parts.pop();
      if (![...key].length || ([...key].length > 1 && !KEYS.includes(key))) throw new Error(`expected a character or ${KEYS.join(", ")}`);
      if (!parts.every((part) => MODIFIERS.includes(part))) throw new Error(`expected ${MODIFIERS.join(", ")} before the +`);
      return { key, modifiers: parts };
    },
  },
  wait: {
    form: "wait [gone] ELEMENT [within SECONDS]",
    about: "Until it can be seen, or not any more. Fails after 10 seconds if nothing else is said.",
    read: (words) => ({ isGone: words.takes("gone"), element: words.element(), seconds: words.within(10) }),
  },
  pause: {
    form: "pause MS",
    about: "Only to see something in the middle of a movement: the other steps wait until nothing moves.",
    read: (words) => ({ ms: words.number("milliseconds", 1, 5000) }),
  },
  picture: {
    form: "picture [NAME] [of ELEMENT]",
    about: "Of the screen or an element. All pictures are also joined into one.",
    read: (words) => {
      let name;
      if (words.words[0] && words.words[0].bare !== "of") {
        name = words.words.shift().bare ?? "";
        if (!/^[a-z0-9][a-z0-9-]{0,39}$/.test(name)) throw new Error("a name has only small letters, digits and -");
      }
      return { name, element: words.takes("of") ? words.element() : undefined };
    },
  },
  measure: {
    form: "measure ELEMENT [PROPERTY...]",
    about: "Place, size and computed styles, such as color or padding-top. Without nth, of up to 10 elements.",
    read: (words) => {
      const element = words.element();
      const properties = words.words.splice(0).map((word) => word.bare ?? "");
      if (!properties.every((name) => /^-{0,2}[a-z][a-z0-9-]*$/i.test(name))) throw new Error("a property is a word such as padding-top");
      return { element, properties };
    },
  },
  list: { form: "list", about: "The buttons, links, tabs, fields and headings on the screen, as steps name them. Cheaper than a picture.", read: () => ({}) },
  size: {
    form: "size WIDTH HEIGHT",
    about: "412 915 at the start. 412 500 is like an open keyboard, 915 412 a turned phone.",
    read: (words) => ({ width: words.number("a width", 100, 3000), height: words.number("a height", 100, 3000) }),
  },
  scheme: { form: "scheme light|dark", about: "Change the colors.", read: (words) => ({ scheme: words.oneOf(["light", "dark"], "a scheme") }) },
  motion: { form: "motion reduced|normal", about: "Whether the user wants less movement.", read: (words) => ({ motion: words.oneOf(["reduced", "normal"], "a kind of motion") }) },
  connection: { form: "connection on|off", about: "Whether the phone reaches the computer. The offline copy of the page is never there on localhost.", read: (words) => ({ isOn: words.oneOf(["on", "off"], "a state") === "on" }) },
};

/** Reads one step for each line. Empty lines and those that begin with # are left out. */
export function readSteps(text) {
  const steps = [];
  const problems = [];
  for (const [index, line] of text.split(/\r?\n/).entries()) {
    const source = line.trim();
    if (source === "" || source.startsWith("#")) continue;
    try {
      const words = new Words(source);
      const name = words.words.shift().bare ?? "";
      if (!Object.hasOwn(STEPS, name)) throw new Error(`there is no such step. There are: ${Object.keys(STEPS).join(", ")}`);
      const step = { step: name, line: index + 1, source, ...STEPS[name].read(words) };
      const [rest] = words.words;
      if (rest) throw new Error(`"${rest.quoted ?? rest.bare}" is too much. Expected: ${STEPS[name].form}`);
      steps.push(step);
    } catch (error) {
      problems.push(`line ${index + 1}: ${source}\n  ${error.message}`);
    }
  }
  if (problems.length > 0) throw new Error(problems.join("\n"));
  if (steps.length === 0) throw new Error("there are no steps");
  return steps;
}

export const EXAMPLE = `open #project=1
picture plan
scroll down 600
tap "Search for products"
tap tab "Instructions"
wait "The best result comes first"
picture task
measure button "Close" width color
back`;

export function help() {
  const steps = Object.values(STEPS).map(({ form, about }) => `  ${form}\n      ${about}`);
  return `Shows the built web page with sample data. Everything is temporary, and it costs nothing.

  bin/try-web                 for your own browser, until ctrl+c
  bin/try-web [OPTIONS] FILE  follows the steps in a file in headless Chrome. - is standard input.

Options:
  --scheme light|dark|both    light if nothing else is said. both runs all steps twice, in the same
                              sample, so the second time finds what the first has changed.
  --limit SECONDS             for everything after the build. The standard is 180.

Write one step on each line. A line that begins with # is a comment.

${steps.join("\n")}

ELEMENT is one of these, and the first one on the screen counts. nth 2 behind it takes the second.
  "Plan"            its visible text or its label. A part is enough if nothing has exactly this text.
  button "Send"     its role, and its name if there are several. Roles: ${Object.keys(ROLES).join(", ")}
  css ".a > b"      a selector. The names of classes change, so prefer the others.

Steps wait up to 5 seconds for their element, and then until nothing moves. A step that fails ends
the run with a picture. Errors of the page and what its Content-Security-Policy blocks are always
shown. Both make the command fail.

Example:
${EXAMPLE.replace(/^/gm, "  ")}
`;
}

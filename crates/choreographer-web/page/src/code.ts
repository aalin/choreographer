// Finds the code in a text in Markdown while the user writes it, and gives a message its form until
// the server has read it. It follows the rules of `markdown.rs` for code and paragraphs. All other
// forms, such as lists, stay as they were written. Tests: `tests/code.mjs`.

import type { Block, Inline } from "./types";

/** From the first character to behind the last one. */
export type Range = [start: number, end: number];

/** A line without what belongs to the quotes and lists around it, and its place in the text. */
type Line = { start: number; text: string };

/** Lines that belong together. Code cannot begin in one part and end in another. */
type Part = {
  type: "text" | "code" | "indented";
  range: Range;
  lines: Line[];
  /** It is in a list or a quote. */
  isInside: boolean;
  /** An empty line is before it. */
  isApart: boolean;
};

/** A quote, or an item of a list whose lines are indented by `width`. */
type Container = {
  width: number;
  isQuote: boolean;
  /** Only its sign was there so far. An empty line ends such an item. */
  isEmpty: boolean;
};

const QUOTE = /^ {0,3}> ?/;
const FENCE = /^( {0,3})(`{3,}(?=[^`]*$)|~{3,})/;
const HEADING = /^ {0,3}#{1,6}( |$)/;
const UNDERLINE = /^ {0,3}(=+|-+) *$/;
const RULE = /^ {0,3}([-_*])( *\1){2,} *$/;
const ITEM = /^( {0,3}(?:[-+*]|(\d{1,9})[.)]))( +|$)/;
const INDENTED = /^ {4}/;

const isBlank = (text: string) => /^ *$/.test(text);

/** The parts of a text that has neither tabs nor empty lines at its start. */
function partsOf(source: string): Part[] {
  const parts: Part[] = [];
  const containers: Container[] = [];
  let open: Part | undefined;
  /** The sign that ends the open block. An indented one has none. */
  let fence: { sign: string; indent: number } | undefined;
  let isApart = false;
  let next = 0;

  for (const whole of source.split("\n")) {
    let start = next;
    let text = whole;
    const end = start + whole.length;
    next = end + 1;
    const skip = (count: number) => {
      start += count;
      text = text.slice(count);
    };
    const begin = (type: Part["type"], lines: Line[]) => {
      open = { type, range: [start, end], lines, isInside: containers.length > 0, isApart };
      parts.push(open);
      isApart = false;
    };

    // Which of the quotes and lists go on.
    let depth = 0;
    for (const container of containers) {
      const { width, isQuote, isEmpty } = container;
      const quote = isQuote ? QUOTE.exec(text) : null;
      if (quote) skip(quote[0].length);
      else if (!isQuote && !isEmpty && isBlank(text)) skip(Math.min(width, text.length));
      else if (!isQuote && !isBlank(text) && /^ */.exec(text)![0].length >= width) skip(width);
      else break;
      container.isEmpty = false;
      depth += 1;
    }
    let goesOn = depth === containers.length;

    if (open && open.type !== "text" && goesOn) {
      if (fence) {
        const { sign, indent } = fence;
        open.range[1] = end;
        if (/^ {0,3}(`+|~+) *$/.exec(text)?.[1]?.startsWith(sign)) {
          open = fence = undefined;
        } else {
          skip(Math.min(indent, /^ */.exec(text)![0].length));
          open.lines.push({ start, text });
        }
        continue;
      }
      if (INDENTED.test(text) || isBlank(text)) {
        // Empty lines only belong to it if more of it follows.
        if (!isBlank(text)) open.range[1] = end;
        skip(Math.min(4, text.length));
        open.lines.push({ start, text });
        continue;
      }
    }
    if (open && open.type !== "text") open = fence = undefined;

    // What begins in this line. A list can begin in a list, in the same line.
    let isDone = false;
    while (!isDone && !INDENTED.test(text)) {
      const isText = open?.type === "text" && goesOn;
      const quote = QUOTE.exec(text);
      const fenced = FENCE.exec(text);
      const item = ITEM.exec(text);
      const isEmpty = !!item && isBlank(text.slice(item[0].length));
      if (quote) {
        containers.length = depth;
        containers.push({ width: 0, isQuote: true, isEmpty: false });
        skip(quote[0].length);
      } else if (fenced) {
        containers.length = depth;
        begin("code", []);
        fence = { sign: fenced[2]!, indent: fenced[1]!.length };
        isDone = true;
        break;
      } else if (HEADING.test(text) || RULE.test(text) || (isText && UNDERLINE.test(text))) {
        containers.length = depth;
        begin("text", [{ start, text }]);
        isDone = true;
      } else if (item && !(isText && (isEmpty || (item[2] ?? "1") !== "1"))) {
        const [, sign = "", , space = ""] = item;
        const width = sign.length + (isEmpty || space.length > 4 ? 1 : space.length);
        containers.length = depth;
        containers.push({ width, isQuote: false, isEmpty });
        skip(Math.min(width, text.length));
      } else {
        break;
      }
      open = undefined;
      depth += 1;
      goesOn = true;
    }
    if (isDone) continue;

    if (isBlank(text)) {
      // A quote ends with an empty line, but a list can go on after it.
      containers.length = depth;
      open = undefined;
      isApart = true;
    } else if (open) {
      // Also if it is less indented than the list that it belongs to.
      open.lines.push({ start, text });
      open.range[1] = end;
    } else {
      containers.length = depth;
      const isIndented = INDENTED.test(text);
      if (isIndented) skip(4);
      begin(isIndented ? "indented" : "text", [{ start, text }]);
    }
  }
  return parts;
}

type Span = { range: Range; text: string };

/** The code in the lines of a text, with its backticks. */
function spansOf(lines: Line[]): Span[] {
  const text = lines.map((line) => line.text).join("\n");
  /** The places of all runs of backticks by their length, the last one first. */
  const runs = new Map<number, number[]>();
  for (const { 0: { length }, index } of [...text.matchAll(/`+/g)].reverse()) {
    const places = runs.get(length);
    if (places) places.push(index);
    else runs.set(length, [index]);
  }
  let line = 0;
  let lineStart = 0;
  /** In the whole source. The places only grow. */
  const placeOf = (at: number) => {
    while (at > lineStart + lines[line]!.text.length) {
      lineStart += lines[line]!.text.length + 1;
      line += 1;
    }
    return lines[line]!.start + at - lineStart;
  };
  const spans: Span[] = [];
  // What follows a backslash is no sign.
  const signs = /\\.|`+/gs;
  for (let sign = signs.exec(text); sign; sign = signs.exec(text)) {
    if (sign[0].startsWith("\\")) continue;
    const { length } = sign[0];
    const start = sign.index + length;
    const places = runs.get(length) ?? [];
    while (places.length > 0 && places.at(-1)! < start) places.pop();
    const end = places.at(-1);
    if (end === undefined) continue;
    signs.lastIndex = end + length;
    const code = text.slice(start, end).replaceAll("\n", " ");
    const isPadded = code.startsWith(" ") && code.endsWith(" ") && !isBlank(code);
    spans.push({
      range: [placeOf(sign.index), placeOf(end + length)],
      text: isPadded ? code.slice(1, -1) : code,
    });
  }
  return spans;
}

/** Control characters, and those that change the direction of the text. The server removes them. */
const UNSAFE = /[^\P{Cc}\n]|[\u202a-\u202e\u2066-\u2069]/gu;

const cleaned = (text: string) => text.replaceAll("\t", "    ").replace(UNSAFE, "");

/** Where a text has code, with its backticks, in the order of the text. */
export function codeIn(text: string): Range[] {
  // Most texts have none. Without a sign for it, only indented lines are code.
  if (!/[`~\t]| {4}/.test(text)) return [];
  // What is around the text is not sent.
  const lead = text.length - text.trimStart().length;
  const source = cleaned(text.trim());
  const ranges = partsOf(source).flatMap(({ type, range, lines }) =>
    type === "text" ? spansOf(lines).map((span) => span.range) : [range]);
  // Places in the text as it was written. They only grow.
  let at = lead;
  let clean = 0;
  const placeOf = (goal: number) => {
    while (clean < goal) {
      clean += cleaned(text[at]!).length;
      at += 1;
    }
    return at;
  };
  return ranges.map(([start, end]) => [placeOf(start), placeOf(end)]);
}

/** The text with this code at its end, such as the path of a file. */
export function withCode(text: string, code: string): string {
  const longest = Math.max(0, ...[...code.matchAll(/`+/g)].map(([run]) => run.length));
  const sign = "`".repeat(longest + 1);
  // A backtick at its beginning or end must not touch the sign.
  const inside = longest > 0 ? ` ${code} ` : code;
  return `${text}${/\S$/.test(text) ? " " : ""}${sign}${inside}${sign}`;
}

/** A sign that means only itself, or the end of a line. */
const ESCAPED = /\\([!-/:-@[-`{-~\n])/g;

/** A message with its code and its paragraphs. */
export function blocksOf(text: string): Block[] {
  const source = cleaned(text.trim());
  const blocks: Block[] = [];
  let content: Inline[] = [];
  const add = (text: string) => {
    const before = content.at(-1);
    if (before?.type === "text") before.text += text;
    else if (text) content.push({ type: "text", text });
  };
  const finish = () => {
    const end = content.at(-1);
    if (end?.type === "text") {
      end.text = end.text.trimEnd();
      if (!end.text) content.pop();
    }
    if (content.length > 0) blocks.push({ type: "paragraph", content });
    content = [];
  };
  for (const { type, range, lines, isInside, isApart } of partsOf(source)) {
    if (type !== "text") {
      finish();
      const text = lines.map((line) => line.text).join("\n");
      blocks.push({ type: "code", text: type === "indented" ? text.replace(/\n[ \n]*$/, "") : text });
      continue;
    }
    if (isApart) finish();
    if (content.length > 0) add("\n");
    // The signs of a list or a quote are before its text.
    let at = range[0] === 0 ? 0 : source.lastIndexOf("\n", range[0] - 1) + 1;
    const plain = (end: number) => {
      const text = source.slice(at, end).replace(ESCAPED, "$1");
      if (isInside) return add(text);
      const isStart = at === 0 || source[at - 1] === "\n";
      const lines = text.split("\n").map((line, index, { length }) => {
        const rest = index > 0 || isStart ? line.trimStart() : line;
        return index < length - 1 ? rest.trimEnd() : rest;
      });
      add(lines.join("\n"));
    };
    for (const span of spansOf(lines)) {
      plain(span.range[0]);
      content.push({ type: "code", text: span.text });
      at = span.range[1];
    }
    plain(range[1]);
  }
  finish();
  return blocks;
}

// All icons of the page. They are lines on a grid of 24 with the same weight, and take the color of
// the text around them. Words next to an icon always say the same.

import type { JSX } from "preact";
import type { ChangeKind, Icon } from "./types";

const draw = (path: string, isFilled = false) => () => (
  <svg
    viewBox="0 0 24 24"
    width="18"
    height="18"
    fill={isFilled ? "currentColor" : "none"}
    stroke="currentColor"
    stroke-width="2.2"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <path d={path} />
  </svg>
);

// A tray with an opening for what comes in.
export const InboxIcon = draw("M4 13.5L6.5 5h11L20 13.5V19H4zM4 13.5h4.5l1.5 2.5h4l1.5-2.5H20");
// Four tiles.
export const ProjectsIcon = draw("M4 4h5v5H4zM15 4h5v5h-5zM4 15h5v5H4zM15 15h5v5h-5z");
export const PauseIcon = draw("M8.5 5.5v13M15.5 5.5v13");
// A speech bubble.
export const CommentIcon = draw("M4.5 5h15v10.5H12l-4.5 4v-4h-3z");
// A plug, for what is connected.
export const AgentIcon = draw("M9 4v5M15 4v5M6.5 9h11v2.5a5.5 5.5 0 0 1-11 0zM12 17v3.5");
export const GoOnIcon = draw("M8 5.5l10 6.5-10 6.5z", true);
// An arrow up.
export const SendIcon = draw("M12 19V5.5M6 11.5l6-6 6 6");
// An arrow down onto a line.
export const DownloadIcon = draw("M12 4.5v10.5M6.5 9.5L12 15l5.5-5.5M5.5 19.5h13");
// A picture with a hill and the sun.
export const ImageIcon = draw("M3.5 4.5h17v15h-17zM4.5 17l5-5 6.5 6.5M15.5 9.5h.01");
export const CameraIcon = draw("M4 8h3.5L9 5.5h6L16.5 8H20v11H4zM12 10.5a2.7 2.7 0 1 0 0 5.4a2.7 2.7 0 1 0 0-5.4");
export const TickIcon = draw("M5 12.5l4.5 4.5L19 7.5");
// Three lines, each with its stop.
export const ListIcon = draw("M4.5 6h.01M10 6h10M4.5 12h.01M10 12h10M4.5 18h.01M10 18h10");
// Three stops with lines between them.
export const GraphIcon = draw("M4 9.5h5v5H4zM15 4h5v5h-5zM15 15h5v5h-5zM9 12h2.5M15 6.5h-1.5q-2 0-2 2v7q0 2 2 2H15");
// One line from stop to stop, each with its text.
export const RowsIcon = draw("M5 5v14M5 5h.01M5 12h.01M5 19h.01M10.5 5H20M10.5 12H20M10.5 19H20");
// Three columns with cards.
export const BoardIcon = draw("M4.5 5v14M12 5v7M19.5 5v10");
// The corners of a frame.
export const AllIcon = draw("M4.5 9V4.5H9M15 4.5h4.5V9M19.5 15v4.5H15M9 19.5H4.5V15");
export const CrossIcon = draw("M6.5 6.5l11 11M17.5 6.5l-11 11");
// Two sheets, one behind the other.
export const CopyIcon = draw("M5.5 8.5h10v10h-10zM8.5 8.5V5.5h10v10h-3");

// Lines that begin further to the right, below a folder.
export const TreeIcon = draw("M4.5 6H20M9 12h11M9 18h11M4.5 6v12M4.5 12h1M4.5 18h1");
// Three columns side by side.
export const ColumnsIcon = draw("M3.5 5h17v14h-17zM9.2 5v14M14.8 5v14");
// A magnifying glass.
export const SearchIcon = draw("M10.5 4.5a6 6 0 1 0 0 12a6 6 0 1 0 0-12M15 15l4.5 4.5");

export const FolderIcon = draw("M3.5 5.5h6l2 3h9v10.5h-17z");
export const FileIcon = draw("M6.5 4.5H13l4.5 4.5v10.5h-11z");
// An arrow to somewhere else.
export const LinkIcon = draw("M7 17L17 7M8.5 7H17v8.5");
// A box in a box.
export const SubmoduleIcon = draw("M4.5 4.5h15v15h-15zM10 10h4v4h-4z");
// An arrow head down, for what opens a list.
export const ChooseIcon = draw("M6 9.5l6 6 6-6");
export const BackIcon = draw("M14.5 5.5L8 12l6.5 6.5");
export const NextIcon = draw("M9.5 5.5L16 12l-6.5 6.5");

export const MinusIcon = draw("M6 12h12");
export const PlusIcon = draw("M12 5.5v13M5.5 12h13");
// A young plant with two leaves.
export const FreshIcon = draw("M12 20v-7.5M12 12.5c0-4.5-2.5-7-7.5-7c0 4.5 2.5 7 7.5 7zM12 15.5c0-3.5 2.5-5.5 7-5.5c0 3.5-2.5 5.5-7 5.5z");
const PencilIcon = draw("M5 19l1-4.5L15.5 5l3.5 3.5L9.5 18z");

/** How something looks. `Disc` has it as an area, and `colorOf` as a text. */
export type Look = "good" | "bad" | "working" | "you" | "rest" | "hold";

/** What a disc can show: also what a proposal does with a task, and what only the page has. */
export type Sign = Icon | ChangeKind | "usage" | "projects" | "fresh" | "decisions";

export const SIGNS: Record<Sign, [Look, () => JSX.Element]> = {
  // A wrench.
  working: ["working", draw("M15.5 4a4.7 4.7 0 1 0 4.5 4.5M12 12l-6.5 6.5")],
  // A magnifier.
  agent_reviews: ["working", draw("M10.5 5a5.5 5.5 0 1 0 0 11a5.5 5.5 0 1 0 0-11M15 15l4.5 4.5")],
  // Two lines that become one.
  merging: ["working", draw("M6 4.5c0 5 6 4.5 6 9.5v6M18 4.5c0 5-6 4.5-6 9.5")],
  on_hold: ["hold", PauseIcon],
  comes_after: ["rest", draw("M6 5v5a4 4 0 0 0 4 4h8M14 9.5l4.5 4.5-4.5 4.5")],
  // An hourglass.
  waits_for_turn: ["rest", draw("M7 5h10L7 19h10z")],
  // Lines of a text whose end is missing.
  needs_instructions: ["rest", draw("M5.5 7h13M5.5 12h13M5.5 17h5")],
  done: ["good", TickIcon],
  cancelled: ["rest", MinusIcon],
  answer: ["you", draw("M8 8.5a4 4 0 1 1 6.2 3.3c-1.5 1-2.2 1.5-2.2 2.7M12 19.5h.01")],
  // A signpost.
  approach: ["you", draw("M5 5h10.5l4 4-4 4H5zM11 13v6.5")],
  // An eye.
  review: ["you", draw("M3 12c3-4.5 6-6.5 9-6.5s6 2 9 6.5c-3 4.5-6 6.5-9 6.5s-6-2-9-6.5zM12 12h.01")],
  failed: ["bad", CrossIcon],
  // A folded map.
  plan: ["you", draw("M3.5 6.5l5.5-2 6 2.5 5.5-2v12.5l-5.5 2-6-2.5-5.5 2zM9 5v12M15 7v12")],
  planner: ["you", CommentIcon],
  // A light bulb.
  idea: ["you", draw("M9.5 15.5c-2-1.2-3.2-3-3.2-5.2a5.7 5.7 0 0 1 11.4 0c0 2.2-1.2 4-3.2 5.2zM10.5 20h3")],
  // A sheet of paper.
  draft: ["you", draw("M6.5 4.5H13l4.5 4.5v10.5h-11zM10.5 14.5h3")],
  warning: ["you", draw("M12 5v8M12 18.5h.01")],
  added: ["good", PlusIcon],
  changed: ["working", PencilIcon],
  removed: ["bad", MinusIcon],
  fresh: ["you", FreshIcon],
  decisions: ["rest", AgentIcon],
  projects: ["rest", ProjectsIcon],
  // A gauge with its needle.
  usage: ["rest", draw("M5.6 18a8.5 8.5 0 1 1 12.8 0M12 13l3.5-4")],
};

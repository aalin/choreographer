// Which part of the graph is visible, and how large. This only calculates, so that Node can test it.

export type Point = { x: number; y: number };

/** Where the left upper corner of the graph is on the screen, and how large everything is. */
export type View = Point & { scale: number };

/** The part of the screen that no button covers. */
export type Room = { left: number; top: number; right: number; bottom: number };

/** The size of the graph or of a box, in the cells of the server. */
export type Size = { width: number; height: number };

/** A cell at the scale 1, in pixels: there, a box has room for two lines of a title. */
export const CELL: Point = { x: 7.25, y: 23 };
/** The scale if there is room for more. Also that of the first view. */
export const NORMAL = 1;
const LARGEST = 2;
/** The free space around the whole graph, and beside the largest box. */
const MARGIN = 16;
/** The user can move the graph so far beyond its end, in parts of the room and of the graph. */
const SLACK = { room: 0.4, graph: 0.5 };

const clamp = (value: number, least: number, most: number) => Math.min(most, Math.max(least, value));

/** The scale at which all of it is visible. The user cannot zoom out any further. */
export function smallest(graph: Size, room: Room): number {
  const wide = (room.right - room.left - 2 * MARGIN) / (graph.width * CELL.x);
  const high = (room.bottom - room.top - 2 * MARGIN) / (graph.height * CELL.y);
  // A room can be tiny for a moment, such as in a window that is being resized.
  return clamp(Math.min(wide, high), 0.01, NORMAL);
}

/** The scale at which a box fills the width of a phone. */
export function largest(box: Size, room: Room): number {
  return clamp((room.right - room.left - 2 * MARGIN) / (box.width * CELL.x), NORMAL, LARGEST);
}

/** The whole graph in the middle. It is left of the buttons in the corner if it would be below them. */
export function whole(graph: Size, room: Room, corner?: Point): View {
  const scale = smallest(graph, room);
  const view = {
    scale,
    x: (room.left + room.right - graph.width * CELL.x * scale) / 2,
    y: (room.top + room.bottom - graph.height * CELL.y * scale) / 2,
  };
  const end = placeOf(view, { x: graph.width, y: graph.height });
  if (!corner || end.x < corner.x || end.y < corner.y) return view;
  return whole(graph, { ...room, right: corner.x });
}

function limitAxis(at: number, length: number, start: number, end: number, isStrict: boolean): number {
  if (isStrict) {
    const isSmall = length + 2 * MARGIN <= end - start;
    return isSmall ? (start + end - length) / 2 : clamp(at, end - MARGIN - length, start + MARGIN);
  }
  const slack = Math.min((end - start) * SLACK.room, length * SLACK.graph);
  return clamp(at, Math.min(start, end - length) - slack, Math.max(start, end - length) + slack);
}

/** Keeps the graph from getting lost. If it is strict, nothing beyond its ends is visible. */
export function limit(view: View, graph: Size, room: Room, isStrict = false): View {
  const { scale } = view;
  return {
    scale,
    x: limitAxis(view.x, graph.width * CELL.x * scale, room.left, room.right, isStrict),
    y: limitAxis(view.y, graph.height * CELL.y * scale, room.top, room.bottom, isStrict),
  };
}

/** Zooms so that what is at this point stays there. */
export function zoom(view: View, point: Point, factor: number, least: number, most: number): View {
  const scale = clamp(view.scale * factor, least, most);
  const change = scale / view.scale;
  return {
    scale,
    x: point.x - (point.x - view.x) * change,
    y: point.y - (point.y - view.y) * change,
  };
}

/** Where a place of the graph is on the screen. */
export function placeOf(view: View, cell: Point): Point {
  return { x: view.x + cell.x * CELL.x * view.scale, y: view.y + cell.y * CELL.y * view.scale };
}

/** The first view: this box can be read, and what follows it is partly visible. */
export function startAt(cell: Point, box: Size, graph: Size, room: Room): View {
  if (smallest(graph, room) >= NORMAL) return whole(graph, room);
  const view = {
    scale: NORMAL,
    x: room.left + (room.right - room.left - box.width * CELL.x) / 4 - cell.x * CELL.x,
    y: room.top + (room.bottom - room.top - box.height * CELL.y) / 3 - cell.y * CELL.y,
  };
  return limit(view, graph, room, true);
}

/** Moves only as far as needed to make this box visible. */
export function reveal(view: View, cell: Point, box: Size, room: Room): View {
  const at = placeOf(view, cell);
  const move = (at: number, length: number, start: number, end: number) =>
    Math.max(start + MARGIN - at, Math.min(0, end - MARGIN - length - at));
  return {
    scale: view.scale,
    x: view.x + move(at.x, box.width * CELL.x * view.scale, room.left, room.right),
    y: view.y + move(at.y, box.height * CELL.y * view.scale, room.top, room.bottom),
  };
}

/** A part of the way between two views. What stays in place at its end does so on the way, too. */
export function between(from: View, to: View, part: number): View {
  const scale = from.scale * (to.scale / from.scale) ** part;
  const isZoom = Math.abs(to.scale / from.scale - 1) > 0.001;
  const way = isZoom ? (scale - from.scale) / (to.scale - from.scale) : part;
  return { scale, x: from.x + (to.x - from.x) * way, y: from.y + (to.y - from.y) * way };
}

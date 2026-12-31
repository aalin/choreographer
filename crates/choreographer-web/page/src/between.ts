// Where the images that the planner opened are between the messages. This only calculates, so that
// Node can test it.

import type { Message, SeenPicture } from "./types";

/**
 * The images by the ID of the message that they follow, and by 0 those before all messages. Each list
 * is one row.
 */
export function placeImages(messages: Pick<Message, "id">[], images: SeenPicture[]): Map<number, SeenPicture[]> {
  const places = new Map<number, SeenPicture[]>();
  for (const image of images) {
    // Its own message is not always there.
    const last = messages.filter(({ id }) => id <= image.after).at(-1)?.id ?? 0;
    places.set(last, [...(places.get(last) ?? []), image]);
  }
  return places;
}

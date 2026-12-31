// Makes images smaller before they leave the device. What decides is apart from what draws, so that
// Node can test it: `tests/images.mjs`.

/** Pixels on the longest side. The models see no more. */
const LONGEST = 2_576;
/** A PNG or WebP below this stays as it is, so that the text in a screenshot stays sharp. */
const SMALL = 2 * 1024 * 1024;
const QUALITY = 0.85;
/** The server takes no larger ones. The same as `MAX_BYTES` in `image.rs`. */
const LARGEST = 10 * 1024 * 1024;

export type Kind = "png" | "jpeg" | "gif" | "webp" | "other";
type Size = { width: number; height: number };

/** The format, by the content. The name and the type of a file can say anything. */
export function kindOf(bytes: Uint8Array): Kind {
  const text = String.fromCharCode(...bytes.subarray(0, 12));
  if (text.startsWith("\x89PNG\r\n\x1a\n")) return "png";
  if (text.startsWith("\xff\xd8\xff")) return "jpeg";
  if (/^GIF8[79]a/.test(text)) return "gif";
  return /^RIFF[^]{4}WEBP/.test(text) ? "webp" : "other";
}

/** The size at which an image is encoded again. Nothing if it stays as it is. */
export function sizeFor(kind: Kind, { width, height }: Size, bytes: number): Size | undefined {
  if (kind === "gif") return undefined;
  const part = Math.min(1, LONGEST / Math.max(width, height));
  // A JPEG can also say where a photo was taken.
  if ((kind === "png" || kind === "webp") && part === 1 && bytes < SMALL) return undefined;
  const scaled = (length: number) => Math.max(1, Math.round(length * part));
  return { width: scaled(width), height: scaled(height) };
}

/** Why an image cannot be sent, for the user. */
export class Unusable extends Error {}

/** The image as it is sent. */
export async function shrink(file: File): Promise<Blob> {
  let bytes;
  try {
    // A copy, because a phone can take the file back.
    bytes = await file.arrayBuffer();
  } catch {
    throw new Unusable(`${file.name} cannot be read. Add it again.`);
  }
  const kind = kindOf(new Uint8Array(bytes));
  const blob = new Blob([bytes], { type: kind === "other" ? file.type : `image/${kind}` });
  const address = URL.createObjectURL(blob);
  try {
    const image = await open(address);
    const size = sizeFor(kind, { width: image.naturalWidth, height: image.naturalHeight }, blob.size);
    const result = size ? await encode(image, size) : blob;
    if (result.size <= LARGEST) return result;
  } catch {
    throw new Unusable(`${file.name} cannot be opened here. Save it as JPEG or PNG and add it again.`);
  } finally {
    URL.revokeObjectURL(address);
  }
  throw new Unusable(`${file.name} is larger than 10 MB. Make it smaller first.`);
}

function open(address: string): Promise<HTMLImageElement> {
  const image = new Image();
  return new Promise((resolve, reject) => {
    image.onload = () => (image.naturalWidth > 0 ? resolve(image) : reject(new Error("it has no size")));
    image.onerror = () => reject(new Error("the browser does not know it"));
    image.src = address;
  });
}

/** The browser turns the image the right way up. */
async function encode(image: HTMLImageElement, { width, height }: Size): Promise<Blob> {
  const canvas = document.createElement("canvas");
  Object.assign(canvas, { width, height });
  const context = canvas.getContext("2d")!;
  // A JPEG has nothing transparent, and that would become black.
  context.fillStyle = "#ffffff";
  context.fillRect(0, 0, width, height);
  context.imageSmoothingQuality = "high";
  context.drawImage(image, 0, 0, width, height);
  const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, "image/jpeg", QUALITY));
  // Safari keeps the memory of old ones for long.
  canvas.width = canvas.height = 0;
  if (!blob) throw new Error("the image could not be encoded");
  return blob;
}

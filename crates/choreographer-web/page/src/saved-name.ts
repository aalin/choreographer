// The name of an image that is saved on the device. Node can test it: `tests/saved-name.mjs`.

/** The endings that fit a type. The first one is added if the name has none of them. */
const ENDINGS = new Map([
  ["image/png", ["png"]],
  ["image/jpeg", ["jpg", "jpeg"]],
  ["image/gif", ["gif"]],
  ["image/webp", ["webp"]],
  ["image/svg+xml", ["svg"]],
]);

/** `type` is that of the content. The name can say anything, or nobody knows it. */
export function savedName(name = "image", type: string): string {
  const endings = ENDINGS.get(type);
  const lower = name.toLowerCase();
  if (!endings || endings.some((ending) => lower.endsWith(`.${ending}`))) return name;
  return `${name}.${endings[0]}`;
}

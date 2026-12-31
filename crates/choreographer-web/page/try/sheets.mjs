// Where each picture goes when they are joined. A model sees pictures of more than about 1560
// pixels only smaller, and pays for each one.

const MAX = 1560;
const GAP = 12;
export const LABEL = 22;

/**
 * Puts pictures with `width`, `height` and `group` into rows, and these onto sheets. Each group begins
 * a new row, so that light is above dark.
 */
export function arrange(pictures) {
  const sheets = [];
  let sheet;
  let row;
  for (const [index, picture] of pictures.entries()) {
    const widest = picture.width > picture.height ? 620 : 300;
    const scale = Math.min(1, widest / picture.width, 690 / picture.height);
    const width = Math.round(picture.width * scale);
    const height = Math.round(picture.height * scale);
    const isNew = !row || row.group !== picture.group || row.right + width + GAP > MAX;
    if (isNew) row = { group: picture.group, top: sheet ? sheet.height : GAP, right: GAP };
    if (!sheet || row.top + LABEL + height + GAP > MAX) {
      sheet = { width: 0, height: GAP, places: [] };
      sheets.push(sheet);
      row = { group: picture.group, top: GAP, right: GAP };
    }
    sheet.places.push({ index, left: row.right, top: row.top, width, height });
    row.right += width + GAP;
    sheet.width = Math.max(sheet.width, row.right);
    sheet.height = Math.max(sheet.height, row.top + LABEL + height + GAP);
  }
  return sheets;
}

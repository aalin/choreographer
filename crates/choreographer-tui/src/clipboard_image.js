// Reads an image from the clipboard of macOS: `osascript -l JavaScript FILE TARGET`.
// Prints the paths of files that were copied in the Finder, or writes a PNG to TARGET. Without an
// image, it does neither.
ObjC.import('AppKit');
function run([target]) {
  const board = $.NSPasteboard.generalPasteboard;
  const items = board.pasteboardItems;
  const files = [];
  for (let i = 0; !items.isNil() && i < items.count; i++) {
    const url = items.objectAtIndex(i).stringForType('public.file-url');
    if (!url.isNil()) files.push($.NSURL.URLWithString(url).path.js);
  }
  // Their icons would be there as images, too.
  if (files.length) return files.join('\0');
  let data = board.dataForType('public.png');
  if (data.isNil()) {
    const tiff = board.dataForType('public.tiff');
    if (tiff.isNil()) return '';
    const image = $.NSBitmapImageRep.imageRepWithData(tiff);
    if (image.isNil()) return '';
    data = image.representationUsingTypeProperties($.NSBitmapImageFileTypePNG, $());
  }
  data.writeToFileAtomically(target, false);
  return '';
}

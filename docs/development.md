# Development

This document is for people who change Choreographer itself: how to check a change, build the web page, try the programs with sample data and make the pictures of the documents again.

## Check your changes

`bin/check` runs the checks that your changes since `choreographer/integration` can affect: a few if only the web page changed, all except the integration tests if only the TUI, the texts, documents or the page changed, otherwise all. `bin/check --all` always runs all, as CI does. The tests use a scripted agent and cost nothing. It needs Node.js for the web page, which `cargo install` does not.

## Build the web page

`bin/build-web` builds the web page after a change of `crates/choreographer-web/page` or of the types that it uses. Commit the result, and after a conflict in it run this again. Run it once in your own checkout as well: worktrees of workers then clone its `node_modules`.

## Change a text of the TUI or the web page

To change a text that the TUI or the web page shows, change it in `crates/choreographer-texts/texts.json` and run `bin/build-web`. Both show it after the next build. New texts go there as well. "The texts of both apps" in [docs/architecture.md](architecture.md) says how to add one and what belongs in the file.

## Try the TUI with sample data

`bin/try-tui` starts the TUI with the scripted agent of the tests and a sample project in many different states. It uses a temporary directory, which it removes when you leave, and never your own installation.

## Try the web page with sample data

`bin/try-web` shows the built web page with the same sample. Without anything else, it prints an address and a code for your own browser, until you press `ctrl+c`. With a file of steps, it follows them in headless Chrome, on a screen like the one of a phone, and says where the pictures are. This opens a task, changes the tab and writes to the planner, in light and dark:

```sh
cat > steps.txt <<'END'
open #project=1
picture plan
tap "Search for products"
tap tab "Instructions"
picture task
measure button "Close" width
open #project=1&planner
tap textbox
size 412 520
type "How do refunds work?"
tap "Send"
wait "How do refunds work?"
picture sent
END
bin/try-web --scheme both steps.txt
```

`bin/try-web --help` lists all steps. They are only data, so none of them can run code or open another address. It needs Node.js and Chrome, and leaves nothing behind except the pictures, also if you interrupt it.

## Make the pictures again

`bin/screenshots` makes the pictures in the README and in `docs/` again: `bin/screenshots tui` those of the TUI, `docs/*.png` and `docs/themes/*.png`, and the picture of `choreographer graph`, `docs/plan-graph.svg`, and `bin/screenshots web` those of the web page on a phone in light and dark, `docs/phone/*.png`.

- You see no window while it draws them from a small project of its own (`bin/sample/calm`), in which only the decision waits that a picture is about, and your own settings do not matter, also not those of Kitty.
- The TUI needs macOS with a display, [termgrab](https://github.com/aalin/termgrab), [Kitty](https://sw.kovidgoyal.net/kitty/) 0.49 or newer, [D2](https://d2lang.com) and the font **Iosevka Term Curly Slab**, and the web page needs Node.js. Both need Google Chrome, which also draws the images in the sample project. On a Retina display, the pictures of the TUI have twice as many pixels as on others. The script says how to install what is missing.
- If a picture fails, the old one stays, and the others are still made. Look at the new pictures before you commit them. `bin/check` and CI never run it.

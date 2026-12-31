// Reads the arguments of `bin/try-web` before anything is built. Prints the time limit, and below it
// what `run.mjs` needs.

import { readFileSync } from "node:fs";
import { help, readSteps } from "./steps.mjs";

const given = process.argv.slice(2);
if (given.includes("--help") || given.includes("-h")) {
  process.stdout.write(help());
  process.exit();
}

function read() {
  let file;
  let limit = 180;
  let schemes = ["light"];
  while (given.length > 0) {
    const argument = given.shift();
    if (argument === "--scheme") {
      const scheme = given.shift();
      if (!["light", "dark", "both"].includes(scheme)) throw new Error("--scheme needs light, dark or both");
      schemes = scheme === "both" ? ["light", "dark"] : [scheme];
    } else if (argument === "--limit") {
      limit = Number(given.shift());
      if (!(Number.isInteger(limit) && limit >= 10 && limit <= 1800)) throw new Error("--limit needs seconds from 10 to 1800");
    } else if (file === undefined && (argument === "-" || !argument.startsWith("-"))) {
      file = argument;
    } else {
      throw new Error(`${argument} is too much. See bin/try-web --help`);
    }
  }
  if (file === undefined) throw new Error("the options need a file with steps. See bin/try-web --help");
  return { limit, schemes, steps: readSteps(readFileSync(file === "-" ? 0 : file, "utf8")) };
}

try {
  const { limit, ...plan } = read();
  console.log(`${limit}\n${JSON.stringify(plan)}`);
} catch (error) {
  console.error(`try-web: ${error.message}`);
  process.exit(2);
}

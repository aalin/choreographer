// esbuild makes the class names. It checks them as well, so a misspelled one fails the build:
// import them with `import * as styles`, because a default import is not checked.
declare module "*.module.css" {
  // Not `string`, which would be `string | undefined` here.
  const classes: Record<string, any>;
  export = classes;
}

declare module "*.css";

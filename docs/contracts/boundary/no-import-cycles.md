# boundary/no-import-cycles

## Catches

- Two or more judged files whose runtime imports form a circle (`pair`).
  A larger tangle, where every member reaches every other, is one
  finding however many circles run through it (`tangle`).
- Runtime edges from static imports, re-exports, `require` calls and
  dynamic `import()` (`reexport`, `require-and-dynamic`). Specifiers
  resolve with the boundary pack's resolver, so `./view.js` reaches
  `view.ts` and `tsconfig.json` paths and `package.json` imports aliases
  count (`extension-alias`).
- Imports used only as types when `verbatimModuleSyntax` is on, since
  TypeScript then keeps them at runtime (`verbatim-module-syntax`).
- Each strongly connected component is reported once, at the first import
  in its alphabetically first file that points into the component
  (`separate-cycles`). The note gives the member count and the shortest
  circle through that import. A change outside the component leaves the
  ledger key (rule and path) alone.

## Does not catch

- Type-only imports and re-exports, and imports TypeScript elides because
  every binding is used only as a type. Neither runs, so neither orders
  module evaluation (`type-only`, `elided-imports`).
- A file that imports itself (`self-import`).
- Imports of packages, builtins and URLs (`packages`): only files in the
  repository are nodes.
- Files matched by the root `exclude` patterns, and edges into them
  (`excluded`).
- Imports the resolver cannot follow: a non-literal specifier, a file it
  cannot read or parse, a manifest it rejects, or resolution past the
  work budget. Those leave the edge out. The banned-imports and
  folder-imports rules report resolution errors when configured, and
  `core/unparseable` reports a file that does not parse.
- Cycles between symbols inside one file, or between directories whose
  files never import each other in a circle.

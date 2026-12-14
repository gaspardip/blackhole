# boundary/no-import-cycles

Only builds with the `development-rules` Cargo feature run this rule.

## Catches

- Two or more judged files whose runtime imports form a circle (`pair`).
  A larger tangle, where every member reaches every other, is one
  finding however many circles run through it (`tangle`).
- Runtime edges from static imports, re-exports, `require` calls and
  dynamic `import()` (`reexport`, `require-and-dynamic`). Specifiers
  resolve with the boundary pack's resolver, so `./view.js` reaches
  `view.ts` and `tsconfig.json` paths and `package.json` imports aliases
  count (`extension-alias`, `package-imports`).
- Each file is judged alone, the way a single-file transpiler with
  `isolatedModules` sees it. A declaration counts only when that file proves
  the compiler keeps it, and a specifier only when every loader that could
  run the file reaches the same repository file; anything less certain is
  left out. A `require` or `import()` call counts wherever it is written,
  conditional or lazy, because the file still depends on what it names.
  `import x = require(...)` used as a value or re-exported through
  `export import y = x.z` counts (`import-equals`, `export-import-alias`),
  and so does every `export { x } from` or `export *` not
  written `export type`, whether `x` is a value (`named-reexport`) or a type
  (`type-reexport`). Mark a type re-export `export type { x } from` to
  drop the edge. `export { type x } from` drops it only without
  `verbatimModuleSyntax`, which keeps it as `export {} from`.
- Imports used only as types when `verbatimModuleSyntax` is on, since
  TypeScript then keeps them at runtime (`verbatim-module-syntax`).
- A `require` in a plain JavaScript file reaches what Node's own `require`
  finds: a `package.json` imports target it names, even `./b.cjs`
  (`explicit-commonjs-target`), and `b/index.js` for `require('./b')` when
  only `b.cjs` sits beside the directory (`commonjs-directory-fallback`).
  A `?` in its name is part of the file name (`commonjs-query-literal`).
- An extensionless or directory `import` in a JavaScript ES module counts,
  since bundlers load it; Node alone would refuse it.
- Each strongly connected component is reported once, at the first import
  in its alphabetically first file that points into the component
  (`separate-cycles`). The note gives the member count and the shortest
  circle through that import. A change outside the component leaves the
  ledger key (rule and path) alone. Checking only some files reports a
  component they belong to at that same place, even when its first file is
  not among them.

## Does not catch

- Imports and re-exports marked `type`, and imports whose every binding
  this file uses only as a type, including `import x = require(...)` and
  a binding used only through an `import y = x.z` alias that is itself
  used only as a type. None of them runs, so none orders module evaluation
  (`type-only`, `elided-imports`, `import-equals-type`,
  `inline-type-reexport`, `import-alias-chain`).
- Imports kept only because `emitDecoratorMetadata` writes a decorated
  member's type into the output (`decorator-metadata`). Seeing those needs
  the other file's declarations.
- An import used only by JSX, which TypeScript keeps as the JSX factory
  (`jsx-factory`). The factory almost always comes from a package, which is
  never a node here.
- `import {} from` and `export {} from` without `verbatimModuleSyntax`,
  which TypeScript erases (`empty-clauses`). A bare `import './b'` counts.
- A specifier that loads different files under `import` and `require`, such
  as a `package.json` imports entry with split conditions, in a file whose
  module format is not declared (`split-conditions`). Which loader runs it
  is not known from the file alone. So does a `package.json` imports entry
  that maps the loader's condition to `null` (`blocked-package-import`),
  including after an invalid array entry (`blocked-after-invalid-target`)
  or a URL target such as `node:fs`, which Node rejects there
  (`url-target-before-null`), and a package's own `exports` condition
  mapped to `null` (`blocked-export-condition`). A `package.json` imports
  or own `exports` target counts only as the exact file it names, since
  Node adds no extension or index file to it (`inexact-package-import`,
  `inexact-self-export`).
  An `import()` in a `.ts`, `.tsx` or `.cts` file counts only when its
  `require` reading agrees, since the compiler may lower it to `require`
  (`lowered-dynamic-import`).
- A specifier that Node, resolving it with no `tsconfig.json`, sends to
  another file than the resolver does: `tsconfig.json` paths that send a
  package's own name somewhere its exports do not
  (`runtime-ignores-tsconfig-paths`), `./b.mjs` with both `b.mjs`
  and `b.mts` present (`exact-runtime-file`), the same through a
  `package.json` imports entry (`package-import-runtime-file`) or the
  package's own name (`package-self-reference`), an extensionless
  `require('./b')` with both `b.js` and `b.ts` present
  (`extensionless-commonjs`), or `b.mjs` as a link to another file. When
  Node finds no file, the resolver's answer stands. Which
  one runs depends on whether the source is compiled first. A repository
  that tracks compiled `.js` files beside their sources loses those edges.
- A specifier starting with `/`, which Node reads from the machine's root
  (`absolute-specifier`), and a target with a `%` escape, which Node decodes
  and the resolver does not (`escaped-package-target`), even when the
  escaped name, in a package's imports or exports, is a link to another
  file or a `.js` target the resolver swaps for `.ts`.
- A builtin name such as `node:fs` or `fs` that `tsconfig.json` paths map
  into the repository: Node loads the builtin (`builtin-path-mapping`).
- A `require('./b')` in plain JavaScript that only `.jsx`, `.mjs` or `.cjs`
  would complete, which Node's `require` never adds
  (`commonjs-extension-order`).
- A static import in a `.ts` or `.tsx` file whose module format is not
  declared is read as an ES module import. When the compiler emits
  CommonJS and `require` would pick a tracked `b.js` beside `b.ts`, the
  edge still goes to `b.ts`.
- A directory `import` in a JavaScript ES module whose directory has a
  `package.json` `main`: the comparison with Node follows `main`, so a
  bundler's other answer drops the edge.
- When `tsconfig.json` extends several parents that disagree on
  `verbatimModuleSyntax`, the resolver takes the first parent's value and
  TypeScript the last one's, so imports used only as types may count or
  drop the other way.
- Imports and re-exports inside `declare module`, `declare namespace` or
  `declare global`, and every import in a `.d.ts` file: none of them emits
  code (`ambient-reexport`). An import used only inside a `declare`
  declaration, such as `declare class C extends B.Base {}`, is erased too
  (`ambient-alias`).
- `process.getBuiltinModule()`, which only returns builtins
  (`builtin-module-lookup`).
- A file that imports itself (`self-import`).
- Imports of packages, builtins and URLs (`packages`): only files in the
  repository are nodes. A workspace package imported by its name counts only
  when its install link is tracked, so a cycle between untracked workspace
  links is missed.
- Files matched by the root `exclude` patterns, and edges into them
  (`excluded`).
- Cycles in a repository whose file list cannot be read. A scanned file
  with an import or load that counts stops the scan with that error instead, so
  no ledger allowance can hide it. The error keeps its class: red when the
  checkout causes it, no verdict when the machine does. A file without one,
  such as a bare `require` reference, only `import type` or only ambient
  declarations, is judged as usual. Without `tsconfig.json` there, every
  import not marked `type` counts. Before a cycle is reported, every member
  is read again, the scanned file too; a member that no longer imports what
  the graph holds stops the scan as changed, and a read that fails stops it
  with that error's class.
- Imports the resolver cannot follow: a non-literal specifier, a file it
  cannot read or parse, a manifest it rejects, or resolution past the
  work budget. Those leave the edge out. The banned-imports and
  folder-imports rules report resolution errors when configured, and
  `core/unparseable` reports a file that does not parse.
- Cycles between symbols inside one file, or between directories whose
  files never import each other in a circle.

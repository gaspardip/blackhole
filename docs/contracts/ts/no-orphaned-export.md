# ts/no-orphaned-export

Only builds with the `development-rules` Cargo feature run this rule.
Blocking in `blackhole ci` under the `findings` gate. `blackhole check` sees
one commit, so it cannot run it.

## Catches

A change that takes away the last import of an exported name, while nothing
left in the head points at the file that exports it
(`last-import-dropped`, `last-user-deleted`). The finding stands at the export,
at the first one of an overloaded function (`overloaded`).

1. The names come from JavaScript and TypeScript files that the change edits,
   renames (`last-user-renamed`) or deletes: what `import { a }`,
   `import { a as b }` (`imported-under-another-name`), `import type { a }` and
   `export { a } from` (`dropped-by-a-barrel`) take. The head version of that
   file no longer contains the name.
2. One file of the head exports the name, by a declaration with `export` or a
   list without `from` (`exported-in-a-list`), and no other regular file
   contains it as a word (`used-elsewhere`, `inside-longer-words`), whatever
   that file holds (`used-in-a-utf16-file`).
3. The dropped specifier pointed at that file (`renamed-in-the-same-change`,
   `taken-through-an-alias`), so an equal name of a package or of another
   folder is not mistaken for it (`taken-from-a-package`,
   `namesake-in-another-folder`).
4. Nothing left points at the file. The specifiers of imports and re-exports
   that take named or default members do not count: they say which members they
   use (`still-imported-by-default`). Every other path does, in any file, since
   it can use the whole module: `export * from` (`handed-on-by-a-barrel`),
   `export * as` (`handed-on-as-a-namespace`), `import * as`
   (`namespace-beside-a-default`), `import()`, `require`, a mock, a component
   file (`namespace-in-a-component`), a configuration file
   (`named-by-its-path`, `named-in-a-yaml-list`, `named-in-a-yaml-map`,
   `named-as-a-yaml-key`).

A path points at a file when its last segment is the file's name, without a
script extension, a query (`loaded-with-a-query`), a closing dot, colon
(`named-at-the-end-of-a-sentence`), exclamation mark or backslash, and a leading
`#`, `~` or `@`. A relative path must also lead to the file from where it stands
(`test-helper-beside-a-namesake-barrel`); any other path needs a `/` or that
leading character (`namespace-through-an-alias`). An `http` or `https` address
points at nothing (`beside-a-url`), and what the file says of itself does not
count (`beside-its-own-path`).

Test helpers count like any other export.

## Fix

Delete the export, or drop only `export` when other code in the file still uses
the name (`no-longer-exported`).

## Allowed

- An export its package publishes: the nearest `package.json` that parses and
  has a `name`, else the root one, has a `*` in its `exports` or holds a path
  that ends in the file's name.
- A type that its own file mentions again (`type-in-a-signature`), since it can
  be part of another export's signature. Its place in an export list is no
  mention (`type-listed-and-nowhere-else`), and a type that shares its name with
  a value is reported (`type-that-is-also-a-value`).
- An export that had no user before the change.

An export that has to stay without a user needs a person: an approval of the
head switches the rule off for that change. The finding can be neither recorded
in the ledger nor objected to.

## Known wrong reports

The rule cannot see these uses of a whole file, and reports an export when no
other use is left. An approval is the way out.

- A glob, a folder read at run time, or a path put together at run time or
  written without a `/`: `import.meta.glob("./*.ts")`,
  `` import(`./${name}.ts`) ``, `join(__dirname, "price")`.
- A path relative to another folder than the one of the file it stands in, or
  one that goes through a symbolic link.
- A path whose file name holds a space or one of `` "'`()<>,;|= ``
  (`"./my price"`), or one with backslashes between its folders, a percent
  escape, a `#fragment`, a line number (`price.ts:12`) or an `&&` right after it.
- A web address, such as a page that loads
  `http://localhost:5173/src/price.ts`.
- A package entry that a bundler gives another name, or one written as a bare
  word (`"main": "server"`).
- A framework that calls an export by its name, when no other file has the name.
- A user outside the commit: a submodule, an untracked generated file, another
  repository.

It also reports an export kept on purpose, such as a sample, and one that was
unused before when the dropped name came from a package path that ends in the
file's name.

## Does not catch

- A name that any other file of the head contains, comments and changelogs
  included (`named-in-the-docs`, `used-by-an-excluded-file`).
- A file that another path still names, even when its use has nothing to do
  with the export: an `import * as` that reads other members, a mock,
  documentation, or a package name that ends in the file's name. In 16 public
  projects that holds for about four in ten files with exports.
- A file that a `.vue`, `.svelte`, `.astro`, excluded or unparseable file
  imports, even by name (`imported-by-an-excluded-file`), and an import that
  such a component file drops.
- A file named `index` (`in-an-index-file`), a declaration file
  (`in-a-declaration-file`), an excluded file (`in-an-excluded-file`), a file
  whose name starts with `#`, `~` or `@` or ends with `!` (`price!.ts`), and one
  with its extension in capitals (`price.TS`).
- Default exports (`exported-as-the-default`).
- A declaration that the change moves, a name that a barrel still hands on by
  name, and names taken by a `require` or `import()` pattern, by a member of a
  namespace that stays imported, or through a specifier without a `/`.
- A file whose base version does not parse (`unreadable-before`).

## Limits

The rule reads every regular file of the head, excluded ones included. A clone
without some of them (`git clone --filter`) ends without a verdict.

This repository's own judge asks for approvals only when a gate waits for a
person, so there an approval cannot clear a verdict that is only
`red (findings)`. The workflow `blackhole init` writes always passes them.

## Provenance

Diff framing from [deslop-please](https://github.com/deterministic-machines/deslop-please) (MIT);
unused exports there are a check of one snapshot.

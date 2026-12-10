import type { Model as Remote } from "https://example.com/model.ts"
import type { Model as Inline } from "data:text/typescript,export%20class%20Model%20%7B%7D"
import type { Model as File } from "file:///model.ts"
import type { Model as Empty } from ""

function update(remote: Remote, inline: Inline, file: File, empty: Empty) {
  remote.value = 1
  inline.value = 1
  file.value = 1
  empty.value = 1
}

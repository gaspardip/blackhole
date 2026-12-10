import { RecordState } from "./barrel"
import * as records from "./source"
import type { Missing } from "unresolved-package"
import type { AlsoMissing } from "./not-present"

function update(first: RecordState, second: records.RecordState, third: Missing, fourth: AlsoMissing) {
  first.value = 1
  second.value = 1
  third.value = 1
  fourth.value = 1
}

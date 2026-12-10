import type { RecordState as Foreign } from "./foreign"

class RecordState {
  value = 0
  update(other: Foreign) {
    other.value = 1
  }
}

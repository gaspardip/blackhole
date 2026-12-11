import { Base } from "./base"
class Derived extends Base {
  reset(other: Base) {
    other.value = 1
  }
}

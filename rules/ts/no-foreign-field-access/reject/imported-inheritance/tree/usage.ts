import { State as Child } from "./child"
import Balance from "./default"
import type Threshold from "./declaration"

const child = new Child()
child.value = 1
Child.count = 1
const balance = new Balance()
balance.amount = 1
function configure(limit: Threshold, child: Child) {
  limit.maximum = 1
  child.value = 2
}

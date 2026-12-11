import Parenthesized from "./parenthesized"
import Asserted from "./asserted"
import Satisfies from "./satisfies"
import NonNull from "./non-null"

function update(a: Parenthesized, b: Asserted, c: Satisfies, d: NonNull) {
  a.value = 1
  b.value = 2
  c.value = 3
  d.value = 4
}

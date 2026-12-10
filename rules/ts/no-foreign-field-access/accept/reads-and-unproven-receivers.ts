class Counter {
  amount = 0
  static count = 0

  reset(other: Counter) {
    other.amount = 0
    this.amount = 0
    const update = () => { other.amount = 1 }
    update()
  }
}
class Derived extends Counter {
  reset(other: Counter) {
    other.amount = 0
    Derived.count = 0
  }
}
class Access {
  set amount(next: number) {}
  accessor limit = 0
}
interface Reading { amount: number }
type Alias = Counter

function use(counter: Counter, access: Access, reading: Reading, alias: Alias) {
  const structural: Counter = { amount: 0, reset() {} }
  structural.amount = 1
  let changing = new Counter()
  changing = structural
  changing.amount = 1
  access.amount = 1
  access.limit = 1
  reading.amount = 1
  alias.amount = 1
  const holder = { counter }
  holder.counter.amount = 1
  Object.assign(counter, { amount: 1 })
  Reflect.set(counter, "amount", 1)
  let sink = 0
  const src = [1]
  ;({ [counter.amount]: sink } = src)
  ;[sink = counter.amount] = src
  return counter.amount + sink
}

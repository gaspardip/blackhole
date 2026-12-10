class Counter {
  static total = 0
  amount = 0
  remaining = [0]
  constructor(public limit = 10) {}
  static set amount(next: number) { Counter.total = next }
}

function change(counter?: Counter) {
  if (counter) counter.amount = 1
  ;(counter as Counter).amount += 1
  ;((counter as Counter).amount)++
  delete counter?.amount
}

function reset(counter: Counter | null | undefined) {
  (counter as Counter).limit ??= 0
  const src = { next: [1, 2] }
  ;({ next: [
    (counter as Counter).amount = 0,
    ...(counter as Counter).remaining
  ] } = src)
  delete (counter as Counter)["amount"]
}

function update(this: Counter) {
  this.amount--
}

const counter = new Counter()
counter.amount = 1
Counter.total = 2

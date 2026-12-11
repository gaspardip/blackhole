declare const k: string
class Wrapped {
  value = 0
  get [("other")]() { return 1 }
}
class Unresolved {
  value = 0
  get [k]() { return 1 }
}
const wrapped = new Wrapped()
wrapped.value = 1
const unresolved = new Unresolved()
unresolved.value = 1

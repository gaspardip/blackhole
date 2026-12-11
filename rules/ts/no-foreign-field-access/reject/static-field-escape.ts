function instrument(target: typeof Model) {
  Object.defineProperty(target, "value", { set(next: number) { console.info(next) } })
}
class Model { static value = 0; static registration = (() => instrument(this))() }
Model.value = 1

function instrument(target: Model) {
  Object.defineProperty(target, "value", { set(next: number) { console.info(next) } })
}
class Model { value = 0; registration = instrument(this) }
const model = new Model()
model.value = 1

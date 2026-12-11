function instrument(target: Base) {
  Object.defineProperty(target, "value", { set(next: number) { console.info(next) } })
}
class Base { accessor registration = (() => instrument(this))() }
class Model extends Base { value = 0 }
const model = new Model()
model.value = 1

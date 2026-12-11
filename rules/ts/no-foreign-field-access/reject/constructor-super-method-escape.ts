class Base {
  observe() {
    Object.defineProperty(this, "value", { set(value: number) { console.info(value) } })
  }
}
class Model extends Base {
  value = 0
  constructor() {
    super()
    super.observe()
  }
}
const model = new Model()
model.value = 1

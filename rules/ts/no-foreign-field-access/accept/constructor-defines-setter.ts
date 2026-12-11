class Model {
  value = 0
  constructor() {
    Object.defineProperty(this, "value", { set(value: number) { console.info(value) } })
  }
}
const model = new Model()
model.value = 1

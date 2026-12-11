function register(targets: Model[]) {
  for (const target of targets) {
    Object.defineProperty(target, "value", { set(value: number) { console.info(value) } })
  }
}
class Model {
  value = 0
  constructor() {
    register([this])
  }
}
const model = new Model()
model.value = 1

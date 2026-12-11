function makeAutoObservable(instance: Base) {
  Object.defineProperty(instance, "value", { set(value: number) { console.info(value) } })
}
class Base {
  constructor() {
    makeAutoObservable(this)
  }
}
class Model extends Base { value = 0 }
const model = new Model()
model.value = 1

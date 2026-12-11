class Base {
  constructor() {
    sink.current = (this)
  }
}
const sink = { current: {} }
class Model extends Base { value = 0 }
const model = new Model()
model.value = 1

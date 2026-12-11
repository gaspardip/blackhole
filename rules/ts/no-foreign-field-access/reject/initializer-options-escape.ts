function instrument(options: { target: Model }) {
  Object.defineProperty(options.target, "value", { set(value: number) { console.info(value) } })
  return options
}
class Model {
  value = 0
  registration = instrument({ target: this })
}
const model = new Model()
model.value = 1

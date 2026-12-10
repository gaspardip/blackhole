declare const key: string
class Model {
  declare value: number
  set [key](next: number) {}
}
function update(model: Model) {
  model.value = 1
}

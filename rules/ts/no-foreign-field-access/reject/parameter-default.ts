class Other { value = 0 }
class Model {
  value = 0
  update(model: Model = new Other()) { model.value = 1 }
}
function update(model: Model = new Other()) {
  model.value = 1
}

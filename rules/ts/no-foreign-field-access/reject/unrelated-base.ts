class Model { value = 0 }
class Base {}
class Other extends Base {
  update(model: Model) { model.value = 1 }
}

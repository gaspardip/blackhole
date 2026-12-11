class Model { value = 0 }
class Written {}
Written = Model
class Reassigned extends Written {
  write(model: Model) { model.value = 1 }
}

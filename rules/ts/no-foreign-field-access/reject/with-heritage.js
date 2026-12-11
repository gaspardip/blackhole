class Model { value = 0 }
class Other {}
const item = new Model()
const scope = { Other: Model }
with (scope) {
  class Inner extends Other {
    edit() { item.value = 1 }
  }
}

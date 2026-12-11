class Model {
  value = 0
}

function replace(base: new () => { value: number }) {
  void base
  return Model
}

@replace
class Base {
  value = 0
}

class Derived extends Base {
  update(item: Model) {
    item.value = 1
  }
}

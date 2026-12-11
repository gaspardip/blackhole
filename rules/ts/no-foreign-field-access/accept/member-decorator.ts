function decorate() {
  return undefined
}

class Model {
  @decorate
  value = 0;

  static count = 0
}

const item = new Model()
item.value = 1
Model.count = 1

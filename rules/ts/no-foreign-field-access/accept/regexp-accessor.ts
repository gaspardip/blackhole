RegExp.prototype.toString = () => "value"

class Model {
  declare value: number;
  set [/computed/](next: number) {}
}

const item = new Model()
item.value = 1

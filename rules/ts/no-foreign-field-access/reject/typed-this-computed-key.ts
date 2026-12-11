class Model { value = 0 }
function f(this: Model) {
  class Other { [this.value++]() {} }
}

declare function dec(value: number): void
class Model { value = 0 }
const item = new Model()

class Child extends Model {
  @dec(item.value = 1)
  method(@dec(item.value = 2) input: number) {}
}

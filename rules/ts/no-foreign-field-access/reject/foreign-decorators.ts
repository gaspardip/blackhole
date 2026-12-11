declare function dec(value: number): void
class Model { value = 0 }
const item = new Model()

class Unrelated {
  @dec(item.value = 1)
  method(@dec(item.value = 2) input: number) {}
}

@dec(item.value = 3)
class Child extends Model {}

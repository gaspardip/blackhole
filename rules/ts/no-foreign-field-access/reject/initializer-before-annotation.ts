interface Valued { value: number }
class Model { value = 0 }
const item: Valued = new Model()
item.value = 1

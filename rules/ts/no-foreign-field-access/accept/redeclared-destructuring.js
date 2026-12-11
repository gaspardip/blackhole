class Model { value = 0 }
var item = new Model()
const other = { item: { value: 3 } }
var { item } = other
item.value = 1

class Model { value = 0 }
const scope = { Model: class { value = 0 } }
with (scope) { var item = new Model() }
item.value = 1

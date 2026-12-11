class Model { static value = 0 }
const scope = { Model: { value: 0 } }
with (scope) { Model.value = 1 }

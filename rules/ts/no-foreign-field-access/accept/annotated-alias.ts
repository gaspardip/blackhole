class Model { value = 0 }
declare function loadModel(): Model
const original: Model = loadModel()
const alias = original
alias.value = 1

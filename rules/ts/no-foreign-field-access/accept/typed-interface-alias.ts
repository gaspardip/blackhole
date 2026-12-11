interface Valued { value: number }
class Model { value = 0 }
const original = new Model()
const alias: Valued = original
alias.value = 1

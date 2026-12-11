class Model { value = 0 }

const first = new Model()
if (false) first = {} as never
first.value = 1

let second = new Model()
if (false) second = {} as never
second.value = 2

let third = new Model()
third = new Model()
third.value = 3

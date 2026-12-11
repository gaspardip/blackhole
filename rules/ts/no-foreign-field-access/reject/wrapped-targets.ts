class Model { value = 0 }
const item = new Model()
delete (item?.value!)
;(item.value satisfies number)++

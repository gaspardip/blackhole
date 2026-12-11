class Model { value = 0 }
declare const Ctor: new () => Model
const item: Model = new Ctor()
item.value = 1

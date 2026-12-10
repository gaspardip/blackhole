import { Model } from "./model"
import { Model as Barrel } from "./barrel"
import * as records from "./model"

class Other {}
declare function mix(base: typeof Other): typeof Other

class Mixed extends mix(Other) {
  write(model: Model) { model.value = 1 }
}
class Namespaced extends records.Model {
  write(model: Model) { model.value = 1 }
}
class Reexported extends Barrel {
  write(model: Model) { model.value = 1 }
}
class Written {}
Written = Model
class Reassigned extends Written {
  write(model: Model) { model.value = 1 }
}
class Direct extends Model {}
class Indirect extends Direct {
  write(model: Model) { model.value = 1 }
}

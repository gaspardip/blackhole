import { Broken } from "./model"
class Model {
  value = 0
  edit(item: Model) {
    class Inner extends Broken {
      edit() { item.value = 1 }
    }
  }
}
function edit(item: Model) {
  class Inner extends Broken {
    edit() { item.value = 1 }
  }
}

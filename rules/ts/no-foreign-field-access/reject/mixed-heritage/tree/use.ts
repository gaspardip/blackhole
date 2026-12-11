import { Broken } from "./broken"
class Model { value = 0 }
class Outer extends Unknown {
  edit(item: Model) {
    class Inner extends Broken {
      edit() { item.value = 1 }
    }
  }
}
class BrokenOuter extends Broken {
  edit(item: Model) {
    class UnknownInner extends Unknown {
      edit() { item.value = 1 }
    }
  }
}
class Subclass extends Model {
  edit(item: Model) {
    class Inner extends Broken {
      edit() { item.value = 1 }
    }
  }
}
class BrokenEnclosingSubclass extends Broken {
  edit(item: Model) {
    class Inner extends Model {
      edit() { item.value = 1 }
    }
  }
}

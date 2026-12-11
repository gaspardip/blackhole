function replace(base: new () => { value: number; count: number }) {
  class Replacement {
    set value(next: number) {
      void next
    }

    count = 0
  }
  void base
  return Replacement
}

@replace
class Model {
  value = 0
  count = 0
}

const item = new Model()
item.value = 1

const replacement = {
  set value(next: number) {
    void next
  },
}

class Model {
  value = 0
  constructor() {
    if (true) {
      return replacement
    }
  }
}

const item = new Model()
item.value = 1

class Bare {
  value = 0
  constructor() {
    return;
  }
}

class Nested {
  value = 0
  constructor() {
    function value() {
      return 1
    }
    void value()
  }
}

class Replacement {
  static count = 0
  value = 0
  constructor() {
    return { value: 1 }
  }
}

const bare = new Bare()
bare.value = 1

const nested = new Nested()
nested.value = 1

const replacement = new Replacement()
replacement.value = 1
Replacement.count = 1

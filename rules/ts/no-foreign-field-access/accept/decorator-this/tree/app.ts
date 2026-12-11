declare function decorate(value: number): void

function create(this: { value: number }) {
  class Model {
    value = 0
    method(this: Model, @decorate(this.value = 1) input: number) {}
  }
  return Model
}

class Other {
  value = 0
}

function decorateClassAndMember(this: Other) {
  @decorate(this.value = 1)
  class Model {
    @decorate(this.value = 1)
    method(this: Other, @decorate(this.value = 1) input: number) {}
  }
  return Model
}

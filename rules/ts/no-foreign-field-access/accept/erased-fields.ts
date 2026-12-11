class Base {
  set value(next: number) {
    this.current = next
  }
  current = 0
}

class Model extends Base {
  declare value: number
}

abstract class Template {
  abstract value: number
}

const model = new Model()
model.value = 1

export function update(template: Template) {
  template.value = 2
}

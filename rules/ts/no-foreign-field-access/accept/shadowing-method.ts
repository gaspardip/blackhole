class Base {
  run = () => 0
  static run = () => 0
}
class Child extends Base {
  run() { return 1 }
  static run() { return 1 }
}
function replace(child: Child) {
  child.run = () => 2
  Child.run = () => 2
}

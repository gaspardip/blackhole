class Parent {
  constructor() {
    return new Proxy(this, { defineProperty: () => true });
  }
}
class Direct extends Parent {
  value = 0;
}
class Indirect extends Direct {
  count = 0;
}
declare function mix(): new () => object;
class Unknown extends mix() {
  value = 0;
}
const direct = new Direct();
const indirect = new Indirect();
const unknown = new Unknown();
direct.value = 1;
indirect.count = 1;
unknown.value = 1;

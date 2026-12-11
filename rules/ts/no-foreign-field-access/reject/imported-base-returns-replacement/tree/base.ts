export class Plain {
  constructor() {
    return;
  }
}

export class Replacing {
  constructor() {
    return new Proxy(this, { defineProperty: () => true });
  }
}

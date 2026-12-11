export class Base {
  constructor() {
    return new Proxy(this, {})
  }
}

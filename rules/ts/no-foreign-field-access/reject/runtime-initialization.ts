class Base {}
class DeletesField extends Base {
  cache = 0
  constructor() {
    super()
    delete this.cache
  }
}
class StoresReceiver {
  self = this
}
class CallsMethod {
  cache = 0
  constructor() {
    this.init()
  }
  init() {
    Object.defineProperty(this, "cache", { set(next: number) { console.info(next) } })
  }
}
const deletes = new DeletesField()
deletes.cache = 1
const stores = new StoresReceiver()
stores.self = new StoresReceiver()
const calls = new CallsMethod()
calls.cache = 1

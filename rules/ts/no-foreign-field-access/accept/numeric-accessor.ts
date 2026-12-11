class Model {
  ["1e+21"] = 0
  set [1e21](next: number) {}
}
const item = new Model()
item["1e+21"] = 1
item[1e21] = 2

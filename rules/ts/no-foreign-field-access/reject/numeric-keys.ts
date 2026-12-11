class Model {
  [1e-7] = 0;
  ["1e+21"] = 0;
}
const item = new Model()
item["1e-7"] = 1
item[1e21] = 1

import type { Model } from "./model"

export function read(model: Model) {
  ;[{ next: model.value }] = [{ next: 1 }]
  return model.value
}

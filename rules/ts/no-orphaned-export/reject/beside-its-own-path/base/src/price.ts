export const source = "src/price.ts";

export const rate = 2;

export function price(net: number) {
  return net * rate;
}

export function tax(net: number) {
  return net / 5;
}

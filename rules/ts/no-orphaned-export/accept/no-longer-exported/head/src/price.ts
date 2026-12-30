export const rate = 2;

export function price(net: number) {
  return net * rate + tax(net);
}

function tax(net: number) {
  return net / 5;
}

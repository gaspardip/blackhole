export const rate = 2;

export function price(net: number) {
  return net * rate;
}

function tax(net: number) {
  return net / 5;
}

export { tax as default };

export const rate = 2;

export function price(net: number) {
  return net * rate;
}

export function tax(net: number): number;
export function tax(net: string): number;
export function tax(net: number | string) {
  return Number(net) / 5;
}

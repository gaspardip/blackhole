import { price, tax } from "./price";

const lowest = 1;

const highest = 1000;

const within = (sum: number) => Math.min(Math.max(sum, lowest), highest);

export const total = (net: number) => within(price(net) + tax(net));

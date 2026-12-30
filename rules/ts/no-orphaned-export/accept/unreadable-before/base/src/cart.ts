import { price, tax } from "./price";

export const total = (net: number) => => price(net) + tax(net);

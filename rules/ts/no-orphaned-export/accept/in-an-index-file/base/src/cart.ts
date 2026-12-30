import { price, tax } from "./price/index";

export const total = (net: number) => price(net) + tax(net);

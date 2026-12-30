import { price, type Tax } from "./price";

export const total = (net: number, tax: Tax) => price(net) * tax.share;

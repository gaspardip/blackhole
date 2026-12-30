import { price, tax as vat } from "./price.js";

export const total = (net: number) => price(net) + vat(net);

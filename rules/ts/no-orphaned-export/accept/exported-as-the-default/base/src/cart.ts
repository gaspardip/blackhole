import { price } from "./price";
import { default as tax } from "./price";

export const total = (net: number) => price(net) + tax(net);

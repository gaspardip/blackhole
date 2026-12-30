import { price, Rate } from "./price";

export const total = (net: number) => price(net, Rate.full);

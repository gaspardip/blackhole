import { price } from "./price";

export const total = (net: number) => price(net, { share: 0 });

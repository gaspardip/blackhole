import { price, type Tax } from "./price";

const none: Tax = { share: 0 };

export const total = (net: number) => price(net, none);

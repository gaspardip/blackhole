import { type money, price, type Tax } from "./price";

const none: Tax = { share: 0 };

export const total = (net: money.Net) => price(net, none);

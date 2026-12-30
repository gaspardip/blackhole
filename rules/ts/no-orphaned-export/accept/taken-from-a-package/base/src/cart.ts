import { tax } from "ledger-tools";
import { price } from "./price";

export const total = (net: number) => price(net) + tax(net);

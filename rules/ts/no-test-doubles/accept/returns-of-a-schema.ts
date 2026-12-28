import { z } from "zod";
import { editor, rates } from "./editor";

export const rate = z.function().returns(z.number());
export const renamed = editor.replace(rates, "rate", "price");

import { shop } from "@scope/shop";

shop("adds to the cart", async ({ cart }) => cart.holds(1));

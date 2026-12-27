import { beforeEach } from "bun:test";

beforeEach(() => {
  globalThis.fetch = async () => new Response("{}");
});

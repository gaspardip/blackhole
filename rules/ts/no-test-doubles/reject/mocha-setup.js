import { beforeEach } from "mocha";

beforeEach(() => {
  globalThis.fetch = async () => new Response("{}");
});

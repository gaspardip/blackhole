import { load } from "./load";

const answer: typeof fetch = async () => new Response("3");
export const total: Promise<number> = load(answer);

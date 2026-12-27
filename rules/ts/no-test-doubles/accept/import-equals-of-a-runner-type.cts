import type vitest = require('vitest');

globalThis.fetch = async () => new Response('3');
export type Runner = typeof vitest;

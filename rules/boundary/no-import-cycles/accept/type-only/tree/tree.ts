import { node } from './node';

export type Tree = { node: typeof node };
export type Leaf = string;
export type * from './node';

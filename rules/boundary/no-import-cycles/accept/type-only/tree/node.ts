import type { Tree } from './tree';
import { type Leaf } from './tree';

export const node = (tree: Tree, leaf: Leaf) => [tree, leaf];

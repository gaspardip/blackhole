import * as B from './b';

declare namespace N {
  export import Alias = B.Base;
}

export type T = N.Alias;

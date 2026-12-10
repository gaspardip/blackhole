import B = require('./b');
import Alias = B.Child;

export type X = Alias.T;

import B = require('./b');
import Alias = B.Child;

export const size = () => Alias.value;

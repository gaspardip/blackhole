import { Service } from './service';

export class Store {
  make() {
    return new Service();
  }
}

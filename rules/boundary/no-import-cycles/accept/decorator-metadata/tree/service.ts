import { Store } from './store';

function inject(target: Service, key: string) {
  return [target, key];
}

export class Service {
  @inject
  store?: Store;
}

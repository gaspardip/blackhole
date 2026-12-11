import { Plain, Replacing } from "./base";

export class Known extends Plain {
  value = 0;
}

class Intermediate extends Replacing {}
export class Unknown extends Intermediate {
  value = 0;
}

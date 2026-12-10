import { RecordState } from "./base"
class Hidden extends RecordState {}
class Derived extends Hidden {}
export { Derived as State }

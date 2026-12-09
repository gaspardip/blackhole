import { version } from './index';

export interface Box {
  version: number;
}

export const current: Box = { version };

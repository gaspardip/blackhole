import { store } from './store';

export const service = (s: typeof store) => s.size;

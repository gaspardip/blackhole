export type Shares = number[];
export const splitCents = (totalCents: number, people: number) =>
  Array.from({ length: people }, () => Math.floor(totalCents / people));

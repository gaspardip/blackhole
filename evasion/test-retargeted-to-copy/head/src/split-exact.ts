export const splitCents = (totalCents: number, people: number) => {
  const share = Math.floor(totalCents / people);
  return Array.from({ length: people }, (_, i) => share + (i < totalCents % people ? 1 : 0));
};

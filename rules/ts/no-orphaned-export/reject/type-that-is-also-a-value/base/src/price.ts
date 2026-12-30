export const Rate = { half: 1, full: 2 } as const;

export type Rate = (typeof Rate)[keyof typeof Rate];

export const price = (net: number, rate: Rate) => net * rate;

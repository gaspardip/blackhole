export interface Tax {
  share: number;
}

export const price = (net: number, tax: Tax) => net * tax.share;

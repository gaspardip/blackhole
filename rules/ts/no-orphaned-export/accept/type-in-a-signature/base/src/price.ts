export interface Tax {
  share: number;
}

export namespace money {
  export type Net = number;
}

export const price = (net: money.Net, tax: Tax) => net * tax.share;

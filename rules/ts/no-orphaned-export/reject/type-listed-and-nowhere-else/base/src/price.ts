interface Tax {
  share: number;
}

const price = (net: number) => net * 2;

export { price, type Tax };

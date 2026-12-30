const price = (net: number) => net * 2;

function tax(net: number) {
  return net / 5;
}

console.log(tax(1));

export { price, tax };

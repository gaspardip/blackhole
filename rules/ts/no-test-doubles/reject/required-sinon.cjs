const sinon = require("sinon").createSandbox();
const rates = require("./rates.cjs");

exports.fixedRates = () => sinon.stub(rates, "rate").returns(2);

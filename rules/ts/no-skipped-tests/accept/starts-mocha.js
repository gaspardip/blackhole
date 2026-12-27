const Mocha = require("mocha");
const { watch } = require("./watch");

watch(Mocha, { ui: "bdd" });

module.exports = { Mocha };

const { copyFileSync, mkdirSync } = require("node:fs");
const { dirname, resolve } = require("node:path");

const source = resolve(__dirname, "../syntax/textmate/enzo.tmLanguage.json");
const destination = resolve(__dirname, "syntaxes/enzo.tmLanguage.json");

mkdirSync(dirname(destination), { recursive: true });
copyFileSync(source, destination);
copyFileSync(resolve(__dirname, "../LICENSE"), resolve(__dirname, "LICENSE.txt"));

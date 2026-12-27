const os = process.platform === "zz" ? require("./b") : require("./c");
console.log(os.g());

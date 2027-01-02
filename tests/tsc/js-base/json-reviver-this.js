console.log(JSON.parse('{"a":[1,{"b":2}],"c":3}', function (k, v) { return k === "b" || k === "0" ? [Array.isArray(this), v] : k === "" ? [Object.keys(this), v] : v; }));

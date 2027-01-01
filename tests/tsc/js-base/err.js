class E extends Error { toString() { return "EE"; } get name() { return "N"; } } console.log(String(new E("m")), new E("m").name, new E("q").message);

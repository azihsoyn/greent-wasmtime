function f(x) { return new Map(x); } console.log(f([[1, 2]]), f([["a"]]).get("a")); try { f(["ab"]); } catch (e) { console.log(e.message); }

var array = Array.prototype; export var slice = array.slice; function f(array) { return array.length; } console.log(f([1, 2]), slice.call([1, 2, 3], 1));

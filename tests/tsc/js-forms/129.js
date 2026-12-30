function f(array) { return array.length; } var array = Array.prototype; var slice = array.slice; console.log(f([1, 2]), slice.call([1, 2, 3], 1));

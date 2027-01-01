// Classes and functions with the names of native ones.
const made = {}; made.Map = class Map { constructor() { this.a = 1; } }; made.Set = function Set() { this.b = 2; };
console.log(new made.Map(), new made.Set(), made.Map.name, made.Set.name, new Map([[1, 2]]).get(1), new Set([3]).has(3));

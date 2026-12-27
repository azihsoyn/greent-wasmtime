function f() { const D = { Up: "UP", Down: "DOWN" } as const; type D = (typeof D)[keyof typeof D]; const flip = (d: D): D => d === D.Up ? D.Down : D.Up; return flip("UP"); } console.log(f());

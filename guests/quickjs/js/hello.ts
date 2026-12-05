interface Point { x: number; y: number }
function norm(p: Point): number { return Math.hypot(p.x, p.y); }
const ps: Point[] = [{ x: 3, y: 4 }, { x: 5, y: 12 }];
print(ps.map(norm).join(" "));

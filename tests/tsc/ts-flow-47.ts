const add = (text: string) => ({ type: "add", text }) as const; const g = (x: { type: "add"; text: string } | { type: "t"; id: number }) => x.type === "add" ? x.text : x.id; console.log(g(add("q")));

interface Ob { next: (v: number) => void; complete?: () => void }
const full = (o: Ob | ((v: number) => void)): Required<Ob> => ({ complete: () => { console.log("default"); }, ...(typeof o === "function" ? { next: o } : o) });
full({ next: (v) => console.log(v), complete: () => console.log("mine") }).complete();
full((v) => console.log(v)).complete();
full({ next: (v) => console.log(v) }).complete();

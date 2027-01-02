const f = Intl.DateTimeFormat; console.log(f.name, f); const n = new Intl.NumberFormat("en-US"); console.log(n instanceof Intl.NumberFormat, n.constructor === Intl.NumberFormat, n.constructor.name);
const t = { F: Intl.NumberFormat, P: Intl.PluralRules }; console.log(new t.F("en-US", { minimumFractionDigits: 2 }).format(1234.5), new t.P("en-US").select(1));

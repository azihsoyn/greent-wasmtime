// Records, grouping, formatting, events and a small LRU cache.
"use strict";
const rand = ((s) => () => ((s = (s * 1103515245 + 12345) & 0x7fffffff) / 0x7fffffff))(42);
const names = ["pen", "ink", "paper", "clip", "tape"], cities = ["Oslo", "Kyoto", "Lima"];
const orders = Array.from({ length: 20000 }, (_, id) => ({ id, item: names[(rand() * 5) | 0], qty: 1 + ((rand() * 9) | 0), price: Math.round(rand() * 5000) / 100, city: cities[(rand() * 3) | 0], at: new Date(Date.UTC(2024, (rand() * 12) | 0, 1 + ((rand() * 28) | 0))), ...(rand() < 0.1 && { gift: true }) }));
const groupBy = (xs, f) => xs.reduce((m, x) => { const k = f(x); (m[k] = m[k] || []).push(x); return m; }, {});
const sum = (xs, f) => xs.reduce((a, x) => a + f(x), 0);
class Lru { constructor(max) { this.max = max; this.map = new Map(); this.hits = 0; } get(k, make) { if (this.map.has(k)) { const v = this.map.get(k); this.map.delete(k); this.map.set(k, v); this.hits++; return v; } const v = make(k); this.map.set(k, v); if (this.map.size > this.max) this.map.delete(this.map.keys().next().value); return v; } }
class Bus { listeners = {}; on(t, f) { (this.listeners[t] ??= new Set()).add(f); return () => this.listeners[t].delete(f); } emit(t, e) { this.listeners[t]?.forEach((f) => f(e)); } }
const bus = new Bus(), seen = []; const off = bus.on("city", (e) => seen.push(e.city)); let total = 0;
for (let k = 0; k < 5; k++) {
  const by = groupBy(orders, (o) => o.city);
  for (const [city, os] of Object.entries(by).sort(([a], [b]) => a.localeCompare(b))) {
    const top = Object.entries(groupBy(os, (o) => o.item)).map(([item, l]) => ({ item, revenue: sum(l, ({ qty, price }) => qty * price) })).sort((a, b) => b.revenue - a.revenue);
    if (k === 0) { bus.emit("city", { city }); console.log(city.padEnd(6), os.length, top.slice(0, 2).map(({ item, revenue }) => `${item}:${revenue.toFixed(2)}`).join(" ")); }
    total += top[0].revenue;
  }
}
off(); bus.emit("city", { city: "none" });
const months = new Map(); for (const o of orders) { const m = o.at.toISOString().slice(0, 7); months.set(m, (months.get(m) ?? 0) + o.qty); } console.log([...months].sort().slice(0, 3), seen, Math.round(total));
const lru = new Lru(50); let len = 0; for (const o of orders) len += lru.get(`${o.item}-${o.qty}-${o.city}`, (k) => k.toUpperCase()).length; console.log(len, lru.hits, orders.filter((o) => o.gift).length, orders[0]);
const { id, ...others } = orders[1]; console.log(id, Object.keys(others), JSON.parse(JSON.stringify(orders[2])).at);

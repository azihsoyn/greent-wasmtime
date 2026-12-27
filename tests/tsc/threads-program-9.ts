// A crawler over a site in memory: a set of seen pages behind a lock, retries and a report.
import { go, Mutex } from "greent:threads";
type Page = { url: string; links: string[]; size: number }; type Result = { ok: true; page: Page } | { ok: false; url: string; error: string };
const site = new Map<string, Page>(); for (let i = 0; i < 60; i++) site.set(`/p${i}`, { url: `/p${i}`, links: [`/p${(i * 7 + 1) % 60}`, `/p${(i * 11 + 3) % 60}`, i % 10 === 0 ? `/missing${i}` : "/p0"], size: (i * 37) % 101 });
const fetchPage = async (url: string): Promise<Page> => { const p = site.get(url); if (!p) throw new TypeError(`404 ${url}`); let h = 0; for (let i = 0; i < 2000; i++) h = (h * 31 + i) | 0; return { ...p, size: p.size + (h & 1) }; };
async function crawl(root: string, { depth = 10, tries = 2 }: { depth?: number; tries?: number } = {}): Promise<Result[]> {
  const seen = new Set<string>([root]); const lock = new Mutex(); const out: Result[] = [];
  const visit = async (url: string, left: number): Promise<void> => {
    let r: Result | undefined; for (let i = 0; i < tries && !r?.ok; i++) { try { r = { ok: true, page: await fetchPage(url) }; } catch (e) { r = { ok: false, url, error: e instanceof Error ? `${e.name}: ${e.message}` : String(e) }; } }
    if (!r) return; const got = r; const next = lock.run(() => { out.push(got); if (!got.ok || left === 0) return []; return got.page.links.filter((l) => !seen.has(l) && !!seen.add(l)); });
    await Promise.all(next.map((l) => go(() => visit(l, left - 1))));
  };
  await visit(root, depth); return out;
}
const all = await crawl("/p0", { depth: 100 }); const good = all.filter((r): r is Extract<Result, { ok: true }> => r.ok); const bad = all.filter((r) => !r.ok);
console.log(all.length, good.length, good.reduce((s, r) => s + r.page.size, 0)); console.log(bad.map((r) => (r.ok ? "" : r.error)).sort());
console.log([...Map.groupBy(good, (r) => r.page.size % 3)].map(([k, v]) => [k, v.length] as [number, number]).sort((a, b) => a[0] - b[0]));

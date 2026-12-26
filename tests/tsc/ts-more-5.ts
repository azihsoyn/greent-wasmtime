// A service with async methods that have no return types, called through fields.
class Repo { #rows = new Map<number, { id: number; name: string }>(); async find(id: number) { return this.#rows.get(id); } async save(r: { id: number; name: string }) { this.#rows.set(r.id, r); return r.id; } async all() { return [...this.#rows.values()]; } }
class Service { constructor(repo: Repo) { this.repo = repo; } private repo: Repo; get = (id: number) => this.repo.find(id); put = async (name: string) => { const id = (await this.repo.all()).length + 1; return this.repo.save({ id, name }); }; }
const s = new Service(new Repo()); (async () => { console.log(await s.put("a"), await s.put("b"), await s.get(2), await s.get(9)); })();

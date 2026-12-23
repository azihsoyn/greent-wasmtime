const wait = (ms) => new Promise((r) => setTimeout(r, ms));
async function job(n) { await wait(n); if (n === 2) throw new Error("bad " + n); return n * 2; }
async function main() { const r = await Promise.all([job(1), job(3)]); console.log(r); try { await job(2); } catch (e) { console.log(e.message); } finally { console.log("end"); } }
main().then(() => console.log("done"));

for (const i = 0; i < 1;) { try { i++; } catch (e) { console.log(e.message); } break; } class A { m() { A = 1; } } try { new A().m(); } catch (e) { console.log(e.message); }

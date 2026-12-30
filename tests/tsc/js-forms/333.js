function D() {} try { throw new D(); } catch (e) { console.log(e instanceof D); }

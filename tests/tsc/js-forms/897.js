const f = (X) => class E extends X {}; const l = [f]; try { l[0](3); } catch (e) { console.log(e.message, e instanceof TypeError); }

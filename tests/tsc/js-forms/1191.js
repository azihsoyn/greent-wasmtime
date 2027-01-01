try { nope; } catch (e) { console.log(e.message); } try { [].reduce((a) => a); } catch (e) { console.log(e.message); } try { new Array(-1); } catch (e) { console.log(e.name, e.message); }

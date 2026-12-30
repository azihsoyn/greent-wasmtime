try { new RegExp("[a--b--]", "v"); } catch (e) { console.log(e.name); } try { new RegExp("[(]", "v"); console.log("no"); } catch (e) { console.log(e.name); }

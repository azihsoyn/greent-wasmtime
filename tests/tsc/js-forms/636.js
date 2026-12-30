const t = new EventTarget(); t.addEventListener("x", function (e) { console.log(this === t, e.type); }); t.dispatchEvent(new Event("x"));

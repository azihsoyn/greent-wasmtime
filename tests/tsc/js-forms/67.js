const n = []; "k=v&k2=v2".replace(/([^=&]+)=([^&]*)/g, function (_, k, v) { n.push([k, v]); }); console.log(n);

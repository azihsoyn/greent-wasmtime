console.log("2024-01".replace(/(?<y>\d+)-(?<m>\d+)/, (...a) => { const { y, m } = a[a.length - 1]; return m + "/" + y; }), "k=v".replace(/(?<k>\w)=(?<v>\w)/, (m, k, v, at, s, g) => g.v + at + s));

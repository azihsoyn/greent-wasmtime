const rep = (...a) => a.slice(1, -2).join("-"); console.log("abc".replace(/(a)(b)(c)/, rep), "abc".replace(/(a)(x)?/, (...a) => String(a[2])));

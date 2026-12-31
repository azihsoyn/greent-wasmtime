class n{r(){return 1}*[Symbol.iterator](){yield 1}} const f=t=>t.prototype; console.log([...new n],typeof f(n).r, typeof f(n)[Symbol.iterator]);

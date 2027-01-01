class n{r(){return 1}*[Symbol.iterator](){yield 1}} class s{q(){return 2}*[Symbol.iterator](){yield 2}} const f=t=>t.prototype; console.log([...new n],[...new s],typeof f(n).r,typeof f(s).q);

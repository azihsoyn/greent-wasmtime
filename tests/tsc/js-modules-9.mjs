// Promise and other classes of the language as parameters and values.
const t0 = () => new Promise((done) => { setTimeout(done, 5); function mk(Promise,ex){ var p=new Promise(function(a,b,c){ex(a,b,c)}); return p} function res(o,d){const r=Object.assign({},d); for(const k in o)r[k]=o[k]; return r} function w(o){o=res(o,{t:0,Promise:Promise}); return mk(o.Promise,function(r){r(5)})} w({}).then(console.log); });
const t1 = () => new Promise((done) => { setTimeout(done, 5); function mk(Promise,options){ return !options.overload&&typeof Promise.prototype.cancel==="function"} console.log(mk(Promise,{})); });
const t2 = () => new Promise((done) => { setTimeout(done, 5); function mk(Promise,ex){ if(!Promise.x&&typeof Promise.prototype.cancel==="function")return 1; return new Promise(ex)} const o={Promise:Promise}; mk(o.Promise,r=>r(2)).then(console.log); });
const t3 = () => new Promise((done) => { setTimeout(done, 5); function constructorReducer(value,reject){var t=typeof value; if(t!=='function'||!value.hasOwnProperty('prototype'))reject("x"); return value} const o={Promise:Promise}; console.log(constructorReducer(o.Promise,()=>console.log("no"))===Promise); });
const t4 = () => new Promise((done) => { setTimeout(done, 5); function q(v){return v.hasOwnProperty("prototype")} console.log(q(Promise), q(()=>1), q(function(){}), q(class{}), q({prototype:1})); });
const t5 = () => new Promise((done) => { setTimeout(done, 5); function q(v){return Object.prototype.hasOwnProperty.call(v,"prototype")} console.log(q(Promise), q(()=>1), q(function(){})); });
const t6 = () => new Promise((done) => { setTimeout(done, 5); const o={m(){},a:()=>1,f:function(){},async g(){}}; for(const k of ["m","a","f","g"])console.log(k,Object.hasOwn(o[k],"prototype"),"prototype" in o[k],"name" in o[k],"nope" in o[k]); class C{static s=1; static t(){}} const h=[C]; console.log(Object.hasOwn(h[0],"s"),Object.hasOwn(h[0],"t"),Object.hasOwn(h[0],"u"),Object.hasOwn(h[0],"prototype")); });
const t7 = () => new Promise((done) => { setTimeout(done, 5); function q(v){return v.hasOwnProperty("prototype")} console.log(q(Promise)); });
await t0();
await t1();
await t2();
await t3();
await t4();
await t5();
await t6();
await t7();

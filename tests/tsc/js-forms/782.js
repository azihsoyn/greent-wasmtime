class A{static s=1} function q(v){return v.hasOwnProperty("s")} console.log(q(A), q({}));

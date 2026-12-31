class R { yo() { return "yo" + this.k; } } class S extends R { k = 1; yo() { const f = super.yo; return typeof f + f.call(this); } } console.log(new S().yo());

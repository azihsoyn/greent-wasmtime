class R { yo() { return "yo" + this.k; } } class S extends R { k = 1; yo() { return super.yo ? super.yo() + "!" : "none"; } } console.log(new S().yo());

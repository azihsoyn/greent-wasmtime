function R() {} R.prototype.yo = function () { return "yo"; }; class S extends R { yo() { return super.yo ? super.yo() + "!" : "none"; } } console.log(new S().yo());

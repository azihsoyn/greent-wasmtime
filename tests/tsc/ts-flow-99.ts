class R { static n = 2; static { console.log(this.name, this.n, R.n); this.n = 3; } static z = this.n + 1; } console.log(R.n, R.z);

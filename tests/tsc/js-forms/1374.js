class R { read() { return "x"; } } console.log(new R({}).read()); (() => { R.Writable = 5; })(); console.log(R.Writable);

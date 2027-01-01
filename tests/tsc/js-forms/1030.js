const K = "go"; class A { [K]() { return 1; } [`${K}2`]() { return 2; } } console.log(new A().go(), new A().go2());

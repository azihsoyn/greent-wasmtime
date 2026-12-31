class A { ["m" + 1]() { return 1; } static ["s" + 1]() { return 2; } get ["g" + 1]() { return 3; } } console.log(new A().m1(), A.s1(), new A().g1);

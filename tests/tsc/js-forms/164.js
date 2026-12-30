class P { get "a-b"() { return 7; } get __c() { return 1; } get $d() { return 2; } } function r(x) { return [x["a-b"], x["__c"], x["$d"]]; } console.log(r(new P()), r({ "a-b": 1 }));

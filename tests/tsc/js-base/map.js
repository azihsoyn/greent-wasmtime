class K { valueOf() { return "a"; } } console.log(new Map([[1, new K()]]).get(1) == "a", new Date(new (class { valueOf() { return 5; } })()).getTime());

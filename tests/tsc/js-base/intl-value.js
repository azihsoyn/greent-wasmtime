const f = Intl.DateTimeFormat; console.log(typeof f); const d = new f("en-US", { timeZone: "UTC", year: "numeric" }); console.log(d.format(new Date(0)));

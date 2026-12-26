type Constructor<T = {}> = new (...args: any[]) => T;
function Timestamped<TBase extends Constructor>(Base: TBase) { return class extends Base { created = 7; age(now: number) { return now - this.created; } }; }
function Named<TBase extends Constructor>(Base: TBase) { return class Named extends Base { label: string; constructor(...args: any[]) { super(...args); this.label = "l"; } get shown() { return `<${this.label}>`; } }; }
class User { name: string; constructor(name: string, n = 1) { this.name = name + n; } hi() { return `hi ${this.name}`; } }
const TUser = Timestamped(User); const both = new (Named(Timestamped(User)))("b"); const u = new TUser("a", 3); console.log(u.hi(), u.age(10), u.created, both.shown, both.age(8), both.hi(), both instanceof User, u instanceof TUser);
class Admin extends Named(User) { level = 2; hi() { return super.hi() + "!" + this.level; } } const a = new Admin("z"); console.log(a.hi(), a.shown, a.label.length); type T1 = InstanceType<typeof TUser>; const f = (t: T1) => t.age(9); console.log(f(u));

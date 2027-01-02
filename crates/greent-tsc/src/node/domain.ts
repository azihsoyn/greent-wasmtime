import { EventEmitter } from "events";

// An error that nothing catches in a domain ends the program here, as without
// the domain: the domain does not get it.
export class Domain extends EventEmitter {
  members: any[] = [];
  add(x: any): void { if (!this.members.includes(x)) this.members.push(x); }
  remove(x: any): void { const i = this.members.indexOf(x); if (i >= 0) this.members.splice(i, 1); }
  enter(): void { const before = active; before_.push(before); active = this; }
  exit(): void { if (before_.length > 0) active = before_.pop()!; }
  run(f: any, ...a: any[]): any {
    this.enter();
    try { return f.apply(this, a); } finally { this.exit(); }
  }
  bind(f: any): any {
    const d: any = this;
    return (...a: any[]): any => { const t: any = __takeThis(); d.enter(); try { return f.apply(t, a); } finally { d.exit(); } };
  }
  intercept(f: any): any {
    const d: any = this;
    return (e: any, ...a: any[]): any => { const t: any = __takeThis(); if (e) { d.emit("error", e); return undefined; } d.enter(); try { return f.apply(t, a); } finally { d.exit(); } };
  }
}
const before_: (Domain | null)[] = [];
let active: Domain | null = null;
export function create(): Domain { return new Domain(); }
export function createDomain(): Domain { return new Domain(); }
class All {
  Domain: any = Domain;
  create: any = create;
  createDomain: any = createDomain;
  get default(): any { return domain; }
  get active(): any { return active; }
  set active(d: any) { active = d; }
}
const domain = new All();
export default domain;

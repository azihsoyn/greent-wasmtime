// `Intl` for English (United States) and Japanese. `modules.rs` adds this file
// to programs that name `Intl` or give `toLocaleString` arguments, and writes
// `Intl.X` as `__Intl_X`.

function __localeOf(of: unknown): string {
  const first = __kind(of) === 6 ? (__size(of) > 0 ? __valueAt(of, 0) : undefined) : of;
  if (first === undefined) return "en-US";
  const name = __text(first);
  if (name === "en-US" || name === "en" || name === "ja-JP" || name === "ja") return name;
  throw new RangeError("the locale " + name + " is not supported");
}
function __localesOf(of: unknown): string[] {
  const out: string[] = [];
  if (__kind(of) === 6) { for (let i = 0; i < __size(of); i++) out.push(__localeOf(__valueAt(of, i))); } else if (of !== undefined) out.push(__localeOf(of));
  return out;
}
function __option(options: unknown, name: string): unknown {
  return options === undefined || options === null ? undefined : __property(options, name);
}
// One of `all`, which are between spaces, or "" if it is not given.
function __choice(options: unknown, name: string, all: string): string {
  const v = __option(options, name);
  if (v === undefined) return "";
  const s = __text(v);
  if (!(" " + all + " ").includes(" " + s + " ")) throw new RangeError("Value " + s + " out of range for Intl options property " + name);
  return s;
}
function __count(options: unknown, name: string, least: number, most: number): number {
  const v = __option(options, name);
  if (v === undefined) return -1;
  const n = __asNumber(v);
  if (!(n >= least && n <= most)) throw new RangeError(name + " value is out of range.");
  return Math.floor(n);
}

// A number of 0 or more in decimal: its digits, and how many of them are
// before the point.
class __Decimal {
  digits: string;
  point: number;
  constructor(a: number) {
    const text = "" + a, e = text.indexOf("e");
    const shown = e < 0 ? text : text.slice(0, e), dot = shown.indexOf(".");
    this.digits = dot < 0 ? shown : shown.slice(0, dot) + shown.slice(dot + 1);
    this.point = (dot < 0 ? shown.length : dot) + (e < 0 ? 0 : Number(text.slice(e + 1)));
    this.trim();
  }
  // No zeros in front; 0 has no digits.
  trim(): void {
    let n = 0;
    while (n < this.digits.length && this.digits.charCodeAt(n) === 48) n++;
    this.digits = this.digits.slice(n);
    this.point = this.digits === "" ? 0 : this.point - n;
  }
  // Keeps the first `n` digits, and rounds a half up.
  keep(n: number): void {
    if (n >= this.digits.length) return;
    if (n < 0) { this.digits = ""; this.point = 0; return; }
    const up = this.digits.charCodeAt(n) >= 53;
    let i = n - 1;
    const d = this.digits;
    if (!up) { this.digits = d.slice(0, n); if (n === 0) this.point = 0; return; }
    while (i >= 0 && d.charCodeAt(i) === 57) i--;
    if (i < 0) { this.digits = "1"; this.point++; return; }
    this.digits = d.slice(0, i) + String.fromCharCode(d.charCodeAt(i) + 1);
  }
  whole(): string { return this.point <= 0 ? "0" : __str_padEnd(this.digits.slice(0, this.point), this.point, "0"); }
  part(): string {
    const all = this.point < 0 ? "0".repeat(-this.point) + this.digits : this.digits.slice(Math.max(this.point, 0));
    let n = all.length;
    while (n > 0 && all.charCodeAt(n - 1) === 48) n--;
    return all.slice(0, n);
  }
}

// The signs of currencies, `_` for a space that does not break. What is not
// there is shown by its code.
const __SIGNS: string = " USD$ EUR€ GBP£ JPY¥ KRW₩ INR₹ CNYCN¥ AUDA$ CADCA$ MXNMX$ BRLR$ NZDNZ$ HKDHK$ TWDNT$ ILS₪ VND₫ PHP₱ XAFFCFA_ XOFF\u202fCFA_ ";
const __NARROW: string = " CNY¥ AUD$ CAD$ MXN$ NZD$ HKD$ TWD$ SGD$ CLP$ COP$ ARS$ PHP₱ SEKkr_ NOKkr_ DKKkr_ ISKkr_ THB฿ IDRRp_ MYRRM_ PLNzł_ CZKKč_ HUFFt_ TRY₺ ZARR_ RUB₽ UAH₴ NGN₦ EGPE£ PKRRs_ BDT৳ ";
function __currencySign(code: string, ja: boolean, narrow: boolean): string {
  if (ja && (code === "JPY" || (code === "CNY" && narrow))) return "￥";
  if (ja && !narrow && code === "CNY") return "元\u00a0";
  const signs = narrow && __NARROW.includes(" " + code) ? __NARROW : __SIGNS;
  const at = ja && !narrow && code === "PHP" ? -1 : signs.indexOf(" " + code);
  return (at < 0 ? code + "_" : signs.slice(at + 4, signs.indexOf(" ", at + 1))).replace("_", "\u00a0");
}

class __Intl_NumberFormat {
  __locale: string;
  __style: string;
  __currency: string = "";
  __as: string;
  __accounting: boolean;
  __sign: string;
  __compact: string = "";
  __groups: boolean = true;
  __whole: number;
  __least: number;
  __most: number;
  __leastAll: number;
  __mostAll: number;
  format: (value: unknown) => string;
  constructor(locales?: unknown, options?: unknown) {
    this.format = (value: unknown): string => this.__format(value);
    this.__locale = __localeOf(locales);
    this.__style = __choice(options, "style", "decimal percent currency unit") || "decimal";
    if (this.__style === "unit") throw new RangeError("the style unit is not supported yet");
    const code = __option(options, "currency");
    if (code !== undefined) {
      this.__currency = __text(code).toUpperCase();
      if (this.__currency.length !== 3) throw new RangeError("Invalid currency code : " + __text(code));
    } else if (this.__style === "currency") throw new TypeError("Currency code is required with currency style.");
    this.__as = __choice(options, "currencyDisplay", "symbol narrowSymbol code name") || "symbol";
    if (this.__as === "name") throw new RangeError("the currencyDisplay name is not supported yet");
    this.__accounting = __choice(options, "currencySign", "standard accounting") === "accounting";
    this.__sign = __choice(options, "signDisplay", "auto always never exceptZero negative") || "auto";
    const notation = __choice(options, "notation", "standard compact scientific engineering");
    if (notation === "scientific" || notation === "engineering") throw new RangeError("the notation " + notation + " is not supported yet");
    if (notation === "compact") this.__compact = __choice(options, "compactDisplay", "short long") || "short";
    const groups = __option(options, "useGrouping");
    this.__groups = groups === undefined || (groups !== false && groups !== "false");
    this.__whole = Math.max(__count(options, "minimumIntegerDigits", 1, 21), 1);
    this.__leastAll = __count(options, "minimumSignificantDigits", 1, 21);
    this.__mostAll = __count(options, "maximumSignificantDigits", 1, 21);
    if (this.__leastAll >= 0 && this.__mostAll < 0) this.__mostAll = 21;
    if (this.__mostAll >= 0 && this.__leastAll < 0) this.__leastAll = 1;
    if (this.__leastAll > this.__mostAll) throw new RangeError("maximumSignificantDigits value is out of range.");
    const money = this.__style === "currency" ? (" JPY KRW VND CLP ISK UGX XAF XOF PYG HUF IDR COP PKR ".includes(" " + this.__currency + " ") ? 0 : 2) : -1;
    let least = __count(options, "minimumFractionDigits", 0, 100), most = __count(options, "maximumFractionDigits", 0, 100);
    if (this.__compact !== "" && least < 0 && most < 0 && this.__mostAll < 0) { this.__least = 0; this.__most = -1; return; }
    const usual = money >= 0 && this.__compact === "" ? money : 0, usualMost = money >= 0 ? money : this.__style === "percent" ? 0 : 3;
    if (least < 0 && most < 0) { least = usual; most = Math.max(usualMost, usual); }
    else if (least < 0) least = Math.min(usual, most);
    else if (most < 0) most = Math.max(usualMost, least);
    if (least > most) throw new RangeError("maximumFractionDigits value is out of range.");
    this.__least = least;
    this.__most = most;
  }
  __round(d: __Decimal): void {
    if (this.__mostAll >= 0) d.keep(this.__mostAll);
    else if (this.__most >= 0) d.keep(d.point + this.__most);
    else d.keep(Math.max(d.point, 2));
  }
  // Digits with their groups, without a sign.
  __digits(d: __Decimal, small: boolean): string {
    let part = d.part(), whole = __str_padStart(d.whole(), this.__whole, "0");
    const least = this.__leastAll >= 0 ? this.__leastAll - (d.digits === "" ? 1 : d.point) : this.__least;
    if (part.length < least) part = __str_padEnd(part, least, "0");
    let out = "";
    if (this.__groups && !(small && whole.length < 5)) {
      for (let i = 0; i < whole.length; i++) {
        if (i > 0 && (whole.length - i) % 3 === 0) out += ",";
        out += whole.charAt(i);
      }
    } else out = whole;
    return part === "" ? out : out + "." + part;
  }
  resolvedOptions(): { locale: string; style: string; currency: string } { return { locale: this.__locale, style: this.__style, currency: this.__currency }; }
  __format(value: unknown): string {
    const x = typeof value === "number" ? value : typeof value === "string" ? Number(value) : value === undefined ? NaN : __asNumber(value);
    const ja = this.__locale.startsWith("ja");
    let text = "", zero = false, unit = "";
    if (x !== x) text = "NaN";
    else if (x === Infinity || x === -Infinity) text = "\u221e";
    else {
      const d = new __Decimal(Math.abs(x));
      if (this.__style === "percent" && d.digits !== "") d.point += 2;
      if (this.__compact === "") { this.__round(d); text = this.__digits(d, false); }
      else {
        const step = ja ? 4 : 3, names = ja ? ["", "万", "億", "兆", "京"] : this.__compact === "long" ? ["", " thousand", " million", " billion", " trillion"] : ["", "K", "M", "B", "T"];
        const rank = (p: number): number => Math.max(0, Math.min(names.length - 1, Math.floor((p - 1) / step)));
        let u = rank(d.point);
        const before = d.point;
        d.point -= u * step;
        this.__round(d);
        // 999,999 is 1M.
        if (d.digits !== "" && rank(d.point + u * step) > u && before > 0) { u++; d.point -= step; }
        unit = names[u];
        text = this.__digits(d, true) + unit;
      }
      zero = d.digits === "";
    }
    const below = x < 0 || (x === 0 && 1 / x < 0), how = this.__sign;
    const minus = below && how !== "never" && !(zero && (how === "exceptZero" || how === "negative"));
    const plus = !below && (how === "always" || (how === "exceptZero" && !zero && x === x));
    if (this.__style === "percent") text += "%";
    if (this.__style === "currency") {
      const sign = this.__as === "code" ? this.__currency + "\u00a0" : __currencySign(this.__currency, ja, this.__as === "narrowSymbol");
      text = sign + text;
      if (this.__accounting && minus && unit === "") return "(" + text + ")";
    }
    return (minus ? "-" : plus ? "+" : "") + text;
  }
}

function __zoneOf(options: unknown): string {
  const zone = __option(options, "timeZone");
  if (zone === undefined) return "UTC";
  const name = __text(zone);
  if (name === "UTC" || name === "Asia/Tokyo") return name;
  if (name === "GMT" || name === "Etc/UTC" || name === "Etc/GMT") return "UTC";
  throw new RangeError("the time zone " + name + " is not supported");
}
const __MONTHS_LONG: string = "January February March April May June July August September October November December";
const __DAYS_LONG: string = "Sunday Monday Tuesday Wednesday Thursday Friday Saturday";

class __Intl_DateTimeFormat {
  __ja: boolean;
  __locale: string;
  __zone: string;
  __date: string;
  __time: string;
  __weekday: string;
  __year: string;
  __month: string;
  __day: string;
  __hour: string;
  __minute: string;
  __second: string;
  __fraction: number;
  __named: string;
  __half: boolean;
  // `needs` is which parts there are if the options name none of them: 1 the
  // date, 2 the time, 3 both; for 5 and 6 that is asked of the date and of the
  // time alone.
  format: (value?: unknown) => string;
  constructor(locales?: unknown, options?: unknown, needs: number = 1) {
    this.format = (value?: unknown): string => this.__format(value);
    this.__locale = __localeOf(locales);
    this.__ja = this.__locale.startsWith("ja");
    this.__zone = __zoneOf(options);
    const short = "numeric 2-digit";
    this.__date = __choice(options, "dateStyle", "full long medium short");
    this.__time = __choice(options, "timeStyle", "full long medium short");
    this.__weekday = __choice(options, "weekday", "narrow short long");
    this.__year = __choice(options, "year", short);
    this.__month = __choice(options, "month", short + " narrow short long");
    this.__day = __choice(options, "day", short);
    this.__hour = __choice(options, "hour", short);
    this.__minute = __choice(options, "minute", short);
    this.__second = __choice(options, "second", short);
    this.__fraction = Math.max(0, __count(options, "fractionalSecondDigits", 1, 3));
    this.__named = __choice(options, "timeZoneName", "short long");
    for (const n of ["era", "dayPeriod", "calendar", "numberingSystem"]) if (__option(options, n) !== undefined) throw new RangeError("the option " + n + " is not supported yet");
    const half = __option(options, "hour12"), cycle = __choice(options, "hourCycle", "h11 h12 h23 h24");
    if (cycle === "h11" || cycle === "h24") throw new RangeError("the hourCycle " + cycle + " is not supported yet");
    this.__half = half !== undefined ? __truthy(half) : cycle !== "" ? cycle === "h12" : !this.__ja;
    const dates = this.__weekday + this.__year + this.__month + this.__day, times = this.__hour + this.__minute + this.__second;
    const styled = this.__date + this.__time !== "";
    if (styled && dates + times !== "") throw new TypeError("Can't set option " + (this.__weekday !== "" ? "weekday" : this.__year !== "" ? "year" : this.__month !== "" ? "month" : this.__day !== "" ? "day" : this.__hour !== "" ? "hour" : this.__minute !== "" ? "minute" : "second") + " when " + (this.__date !== "" ? "dateStyle" : "timeStyle") + " is used");
    if (needs === 5 && this.__time !== "") throw new TypeError("Invalid option : timeStyle");
    if (needs === 6 && this.__date !== "") throw new TypeError("Invalid option : dateStyle");
    if (styled) return;
    const none = needs === 5 ? dates === "" : needs === 6 ? times === "" && this.__fraction === 0 : dates + times === "" && this.__fraction === 0;
    if (none && (needs & 3) !== 2) { this.__year = "numeric"; this.__month = "numeric"; this.__day = "numeric"; }
    if (none && (needs & 3) !== 1) { this.__hour = "numeric"; this.__minute = "2-digit"; this.__second = "2-digit"; }
  }
  __dateText(at: Date): string {
    let weekday = this.__weekday, year = this.__year, month = this.__month, day = this.__day;
    const ja = this.__ja, style = this.__date;
    if (style !== "") {
      weekday = style === "full" ? "long" : "";
      year = style === "short" && !ja ? "2-digit" : "numeric";
      month = style === "short" || style === "medium" ? (ja ? "2-digit" : style === "short" ? "numeric" : "short") : "long";
      day = ja && (style === "short" || style === "medium") ? "2-digit" : "numeric";
    }
    const number = (n: number, how: string): string => how === "" ? "" : how === "2-digit" ? __pad(n % 100, 2) : "" + n;
    const y = number(at.__part(0), year), d = number(at.__part(2), day), m = at.__part(1);
    const words = month === "long" || month === "short" || month === "narrow";
    const name = (all: string, i: number, how: string): string => { const n = all.split(" ")[i]; return how === "long" ? n : n.slice(0, how === "narrow" ? 1 : 3); };
    if (ja) {
      const w = weekday === "" ? "" : "日月火水木金土".charAt(at.__part(3)) + (weekday === "long" ? "曜日" : "");
      let text = "";
      if (words) text = (y === "" ? "" : y + "年") + (m + 1) + "月" + (d === "" ? "" : d + "日");
      else if (month === "") text = (y === "" ? "" : y + "年") + (d === "" ? "" : d + "日");
      else {
        const parts: string[] = [];
        for (const p of [y, number(m + 1, month), d]) if (p !== "") parts.push(p);
        text = parts.length === 1 ? parts[0] + "月" : parts.join("/");
      }
      return text === "" || w === "" ? text + w : d === "" ? text + " " + w : weekday === "long" ? text + w : text + "(" + w + ")";
    }
    const w = weekday === "" ? "" : name(__DAYS_LONG, at.__part(3), weekday);
    let text = "";
    if (words) {
      text = name(__MONTHS_LONG, m, month) + (d === "" ? "" : " " + d);
      if (y !== "") text += (d === "" ? " " : ", ") + y;
    } else {
      const parts: string[] = [];
      for (const p of [number(m + 1, month), d, y]) if (p !== "") parts.push(p);
      text = parts.join("/");
      if (month === "" && d !== "" && w !== "" && y === "") return d + " " + w;
    }
    return w === "" ? text : text === "" ? w : d === "" ? text + " " + w : w + ", " + text;
  }
  __timeText(at: Date): string {
    let hour = this.__hour, minute = this.__minute, second = this.__second, named = this.__named;
    const style = this.__time;
    if (style !== "") {
      hour = "numeric";
      minute = "2-digit";
      second = style === "short" ? "" : "2-digit";
      named = style === "full" ? "long" : style === "long" ? "short" : "";
    }
    if (hour + minute + second === "" && this.__fraction === 0) return "";
    const h = at.__part(4), ja = this.__ja, shown = this.__half ? (h % 12 === 0 ? 12 : h % 12) : h;
    const parts: string[] = [];
    if (hour !== "") parts.push(hour === "2-digit" || (!this.__half && !ja) ? __pad(shown, 2) : "" + shown);
    if (minute !== "") parts.push(hour !== "" || second !== "" || minute !== "numeric" && hour !== "" ? __pad(at.__part(5), 2) : "" + at.__part(5));
    if (second !== "" || this.__fraction > 0) {
      let s = parts.length > 0 ? __pad(at.__part(6), 2) : "" + at.__part(6);
      if (this.__fraction > 0) s += "." + __pad(at.__part(7), 3).slice(0, this.__fraction);
      parts.push(s);
    }
    let text = parts.join(":");
    if (hour !== "" && this.__half) text = ja ? (h < 12 ? "午前" : "午後") + __pad(h % 12, hour === "2-digit" ? 2 : 1) + text.slice(parts[0].length) : text + (h < 12 ? " AM" : " PM");
    if (ja && parts.length === 1) text += hour !== "" ? "時" : minute !== "" ? "分" : "秒";
    if (named !== "") {
      const tokyo = this.__zone !== "UTC";
      if (ja) text = named === "long" && style !== "" ? text.replace(":", "時").replace(":", "分") + "秒 " + (tokyo ? "日本標準時" : "協定世界時") : text + " " + (named === "long" ? (tokyo ? "日本標準時" : "協定世界時") : tokyo ? "JST" : "UTC");
      else text += " " + (named === "long" ? (tokyo ? "Japan Standard Time" : "Coordinated Universal Time") : tokyo ? "GMT+9" : "UTC");
    }
    return text;
  }
  resolvedOptions(): { locale: string; timeZone: string } { return { locale: this.__locale, timeZone: this.__zone }; }
  __format(value?: unknown): string {
    const t = value === undefined ? Date.now() : value instanceof Date ? value.__time : __asNumber(value);
    if (!(Math.abs(t) <= 8.64e15)) throw new RangeError("Invalid time value");
    const at = new Date(t + (this.__zone === "Asia/Tokyo" ? 32400000 : 0));
    const date = this.__dateText(at), time = this.__timeText(at);
    if (date === "" || time === "") return date + time;
    const long = this.__date === "full" || this.__date === "long" || (this.__date === "" && this.__month === "long");
    return date + (this.__ja ? " " : long ? " at " : ", ") + time;
  }
}

class __Intl_PluralRules {
  __ja: boolean;
  __ordinal: boolean;
  constructor(locales?: unknown, options?: unknown) {
    this.__ja = __localeOf(locales).startsWith("ja");
    this.__ordinal = __choice(options, "type", "cardinal ordinal") === "ordinal";
  }
  select(n: number): string {
    if (this.__ja) return "other";
    if (!this.__ordinal) return Math.abs(n) === 1 ? "one" : "other";
    const a = Math.abs(n), ten = a % 10, hundred = a % 100;
    return ten === 1 && hundred !== 11 ? "one" : ten === 2 && hundred !== 12 ? "two" : ten === 3 && hundred !== 13 ? "few" : "other";
  }
}

class __Intl_ListFormat {
  __ja: boolean;
  __word: string;
  __style: string;
  constructor(locales?: unknown, options?: unknown) {
    this.__ja = __localeOf(locales).startsWith("ja");
    this.__style = __choice(options, "style", "long short narrow") || "long";
    const type = __choice(options, "type", "conjunction disjunction unit");
    if (type === "unit") throw new RangeError("the type unit is not supported yet");
    this.__word = type === "disjunction" ? "or" : this.__style === "long" ? "and" : this.__style === "short" ? "&" : "";
  }
  format(list: unknown): string {
    const all: string[] = [];
    for (const x of __itemsOf(list)) all.push(__text(x));
    const n = all.length;
    if (n < 2) return n === 0 ? "" : all[0];
    if (this.__ja) return this.__word === "or" ? all.slice(0, n - 1).join("、") + "、または" + all[n - 1] : all.join("、");
    const word = this.__word === "" ? "" : this.__word + " ";
    if (n === 2) return all[0] + (word === "" ? ", " : " " + word) + all[1];
    return all.slice(0, n - 1).join(", ") + ", " + word + all[n - 1];
  }
}

class __Intl_Collator {
  __numeric: boolean;
  __base: boolean;
  compare: (a: unknown, b: unknown) => number;
  constructor(locales?: unknown, options?: unknown) {
    __localeOf(locales);
    this.__numeric = __truthy(__option(options, "numeric"));
    const how = __choice(options, "sensitivity", "base accent case variant");
    if (how === "case") throw new RangeError("the sensitivity case is not supported yet");
    this.__base = how === "base" || how === "accent";
    this.compare = (a: unknown, b: unknown): number => this.__compare(__text(a), __text(b));
  }
  __compare(a: string, b: string): number {
    const x = a.toLowerCase(), y = b.toLowerCase();
    const first = this.__numeric ? this.__numbers(x, y) : x.localeCompare(y);
    // Case decides only between strings that are else the same.
    return first !== 0 || this.__base ? first : a.localeCompare(b);
  }
  __numbers(x: string, y: string): number {
    const digit = (s: string, i: number): boolean => i < s.length && s.charCodeAt(i) >= 48 && s.charCodeAt(i) <= 57;
    let i = 0, j = 0;
    while (i < x.length && j < y.length) {
      const number = digit(x, i);
      if (number !== digit(y, j)) return x.slice(i).localeCompare(y.slice(j));
      let p = i, q = j;
      while (p < x.length && digit(x, p) === number) p++;
      while (q < y.length && digit(y, q) === number) q++;
      const s = x.slice(i, p), t = y.slice(j, q), d = number ? Number(s) - Number(t) : s.localeCompare(t);
      if (d !== 0) return d < 0 ? -1 : 1;
      i = p;
      j = q;
    }
    return i < x.length ? 1 : j < y.length ? -1 : 0;
  }
}

type __Intl_NumberFormatOptions = unknown;
type __Intl_DateTimeFormatOptions = unknown;
type __Intl_CollatorOptions = unknown;
type __Intl_PluralRulesOptions = unknown;
type __Intl_ListFormatOptions = unknown;

// `x.toLocaleString(locales, options)` and the two of dates; see `needs`.
function __toLocale(x: unknown, needs: number, locales?: unknown, options?: unknown): string {
  if (x instanceof Date) return x.__time !== x.__time ? "Invalid Date" : new __Intl_DateTimeFormat(locales, options, needs).format(x);
  const kind = __kind(x);
  if (kind < 2) throw new TypeError("Cannot read properties of " + (kind === 0 ? "null" : "undefined") + " (reading 'toLocaleString')");
  if (needs !== 3) throw new TypeError("x.toLocale" + (needs === 5 ? "Date" : "Time") + "String is not a function");
  if (typeof x === "number") return new __Intl_NumberFormat(locales, options).format(x);
  if (kind !== 6) return __text(x);
  let out = "";
  for (let i = 0; i < __size(x); i++) {
    const v = __valueAt(x, i);
    out += (i > 0 ? "," : "") + (v === undefined || v === null ? "" : __toLocale(v, 3, locales, options));
  }
  return out;
}
function __localeCompare(a: unknown, b: unknown, locales?: unknown, options?: unknown): number { return new __Intl_Collator(locales, options).__compare(__text(a), __text(b)); }

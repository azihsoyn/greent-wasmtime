// `Intl` for English (United States) and Japanese. `modules.rs` adds this file
// to programs that name `Intl` or give `toLocaleString` arguments, and writes
// `Intl.X` as `__Intl_X`.

// `keep`: of an extension such as `-u-ca-gregory-nu-latn`, dates keep all (2),
// and numbers the digits (1).
function __localeOf(of: unknown, keep: number = 0): string {
  const first = __kind(of) === 6 ? (__size(of) > 0 ? __valueAt(of, 0) : undefined) : of;
  if (first === undefined) return "en-US";
  // Node takes `en-US` for a language that no one speaks, such as `generic`.
  if (/^[a-z]{5,8}$/i.test(__text(first))) return "en-US";
  const all = __text(first), at = all.indexOf("-u-"), name = at < 0 ? all : all.slice(0, at), more = at < 0 ? "" : all.slice(at);
  if ((name !== "en-US" && name !== "en" && name !== "ja-JP" && name !== "ja") || (more !== "" && more !== "-u-ca-gregory" && more !== "-u-nu-latn" && more !== "-u-ca-gregory-nu-latn")) throw new RangeError("the locale " + all + " is not supported");
  return name + (keep === 2 ? more : keep === 1 && more.endsWith("nu-latn") ? "-u-nu-latn" : "");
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

// For `formatToParts`: marks `text` as a part of type `type` when `on`. The
// marks are characters for private use.
function __part(on: boolean, type: string, text: string): string {
  return on && text !== "" ? "\uE000" + type + "\uE001" + text + "\uE002" : text;
}
function __partsOf(text: string): { type: string; value: string }[] {
  const out: { type: string; value: string }[] = [];
  let from = 0;
  while (from < text.length) {
    const at = text.indexOf("\uE000", from);
    if (at !== from) out.push({ type: "literal", value: text.slice(from, at < 0 ? text.length : at) });
    if (at < 0) break;
    const mid = text.indexOf("\uE001", at), end = text.indexOf("\uE002", mid);
    out.push({ type: text.slice(at + 1, mid), value: text.slice(mid + 1, end) });
    from = end + 1;
  }
  return out;
}
function __supportedOf(of: unknown): string[] {
  const all: string[] = [], out: string[] = [];
  if (__kind(of) === 6) { for (let i = 0; i < __size(of); i++) all.push(__text(__valueAt(of, i))); } else if (of !== undefined) all.push(__text(of));
  for (const l of all) if ((l === "en-US" || l === "en" || l === "ja-JP" || l === "ja") && !out.includes(l)) out.push(l);
  return out;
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

// Each unit: its English forms (short, long, narrow), then its Japanese forms.
// A form is two when 1 has its own.
const __UNITS: string[] = [
  "acre;# ac;# acre|# acres;#ac;# ac;# エーカー;#ac",
  "bit;# bit;# bit|# bits;#bit;# bit;# ビット;#b",
  "byte;# byte;# byte|# bytes;#B;# byte;# バイト;#B",
  "celsius;#°C;# degree Celsius|# degrees Celsius;#°C;#°C;摂氏 # 度;#°C",
  "centimeter;# cm;# centimeter|# centimeters;#cm;# cm;# センチメートル;#cm",
  "day;# day|# days;# day|# days;#d;# 日;# 日;#d",
  "degree;# deg;# degree|# degrees;#°;# 度;# 度;#°",
  "fahrenheit;#°F;# degree Fahrenheit|# degrees Fahrenheit;#°;#°F;華氏 # 度;#°F",
  "fluid-ounce;# fl oz;# fluid ounce|# fluid ounces;#fl oz;# fl oz;# 液量オンス;#fl oz",
  "foot;# ft;# foot|# feet;#′;# ft;# フィート;#′",
  "gallon;# gal;# gallon|# gallons;#gal;# gal;# ガロン;#gal",
  "gigabit;# Gb;# gigabit|# gigabits;#Gb;# Gb;# ギガビット;#Gb",
  "gigabyte;# GB;# gigabyte|# gigabytes;#GB;# GB;# ギガバイト;#GB",
  "gram;# g;# gram|# grams;#g;# g;# グラム;#g",
  "hectare;# ha;# hectare|# hectares;#ha;# ha;# ヘクタール;#ha",
  "hour;# hr;# hour|# hours;#h;# 時間;# 時間;#h",
  "inch;# in;# inch|# inches;#″;# in;# インチ;#″",
  "kilobit;# kb;# kilobit|# kilobits;#kb;# kb;# キロビット;#kb",
  "kilobyte;# kB;# kilobyte|# kilobytes;#kB;# KB;# キロバイト;#KB",
  "kilogram;# kg;# kilogram|# kilograms;#kg;# kg;# キログラム;#kg",
  "kilometer;# km;# kilometer|# kilometers;#km;# km;# キロメートル;#km",
  "liter;# L;# liter|# liters;#L;# L;# リットル;#L",
  "megabit;# Mb;# megabit|# megabits;#Mb;# Mb;# メガビット;#Mb",
  "megabyte;# MB;# megabyte|# megabytes;#MB;# MB;# メガバイト;#MB",
  "meter;# m;# meter|# meters;#m;# m;# メートル;#m",
  "microsecond;# μs;# microsecond|# microseconds;#μs;# μs;# マイクロ秒;#μs",
  "mile;# mi;# mile|# miles;#mi;# mi;# マイル;#mi",
  "mile-scandinavian;# smi;# mile-scandinavian|# miles-scandinavian;#smi;# smi;# スカンジナビアマイル;#smi",
  "milliliter;# mL;# milliliter|# milliliters;#mL;# ml;# ミリリットル;#ml",
  "millimeter;# mm;# millimeter|# millimeters;#mm;# mm;# ミリメートル;#mm",
  "millisecond;# ms;# millisecond|# milliseconds;#ms;# ms;# ミリ秒;#ms",
  "minute;# min;# minute|# minutes;#m;# 分;# 分;#m",
  "month;# mth|# mths;# month|# months;#m;# か月;# か月;#m",
  "nanosecond;# ns;# nanosecond|# nanoseconds;#ns;# ns;# ナノ秒;#ns",
  "ounce;# oz;# ounce|# ounces;#oz;# oz;# オンス;#oz",
  "percent;#%;# percent;#%;#%;# パーセント;#%",
  "petabyte;# PB;# petabyte|# petabytes;#PB;# PB;# ペタバイト;#PB",
  "pound;# lb;# pound|# pounds;##;# lb;# ポンド;#lb",
  "second;# sec;# second|# seconds;#s;# 秒;# 秒;#s",
  "stone;# st;# stone|# stones;#st;# st;# ストーン;#st",
  "terabit;# Tb;# terabit|# terabits;#Tb;# Tb;# テラビット;#Tb",
  "terabyte;# TB;# terabyte|# terabytes;#TB;# TB;# テラバイト;#TB",
  "week;# wk|# wks;# week|# weeks;#w;# 週間;# 週間;#w",
  "yard;# yd;# yard|# yards;#yd;# yd;# ヤード;#yd",
  "year;# yr|# yrs;# year|# years;#y;# 年;# 年;#y",
  "kilometer-per-hour;# km/h;# kilometer per hour|# kilometers per hour;#km/h;# km/h;時速 # キロメートル;#km/h",
  "mile-per-hour;# mph;# mile per hour|# miles per hour;#mph;# mph;時速 # マイル;#mi/h",
  "meter-per-second;# m/s;# meter per second|# meters per second;#m/s;# m/s;秒速 # メートル;#m/s",
];

class __Intl_NumberFormat {
  __locale: string;
  __style: string;
  __currency: string = "";
  __as: string;
  __accounting: boolean;
  __sign: string;
  __compact: string = "";
  __unit: string = "";
  __unitShown: string = "";
  // The forms of the unit, with `#` for the number.
  __around: string[] = [];
  __groups: boolean = true;
  __whole: number;
  __least: number;
  __most: number;
  __leastAll: number;
  __mostAll: number;
  format: (value: unknown) => string;
  constructor(locales?: unknown, options?: unknown) {
    this.format = (value: unknown): string => this.__format(value);
    this.__locale = __localeOf(locales, 1);
    this.__style = __choice(options, "style", "decimal percent currency unit") || "decimal";
    const unit = __option(options, "unit"), shown = __choice(options, "unitDisplay", "short long narrow") || "short";
    if (unit !== undefined) {
      const name = __text(unit), row = __UNITS.find((u: string): boolean => u.startsWith(name + ";"));
      if (row === undefined) throw new RangeError("Invalid unit argument for Intl.NumberFormat() '" + name + "'");
      if (this.__style === "unit") {
        this.__unit = name;
        this.__unitShown = shown;
        this.__around = row.split(";")[(this.__locale.startsWith("ja") ? 4 : 1) + (shown === "short" ? 0 : shown === "long" ? 1 : 2)].split("|");
      }
    } else if (this.__style === "unit") throw new TypeError("Invalid unit argument for Intl.NumberFormat() ''");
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
  static supportedLocalesOf(of: unknown): string[] { return __supportedOf(of); }
  formatToParts(value: unknown): { type: string; value: string }[] {
    const s = this.__plain(value), out: { type: string; value: string }[] = [];
    const around = this.__unit === "" ? ["", ""] : this.__form(s).split("#");
    if (around[0] !== "") out.push({ type: "unit", value: around[0].trimEnd() }, { type: "literal", value: " " });
    let point = false, digits = false;
    for (let i = 0; i < s.length;) {
      const c = s.charAt(i), from = i;
      let type = "literal";
      if (c >= "0" && c <= "9") {
        while (i < s.length && s.charAt(i) >= "0" && s.charAt(i) <= "9") i++;
        type = point ? "fraction" : "integer";
        digits = true;
      } else if (s.startsWith("NaN", i)) { i += 3; type = "nan"; digits = true; }
      else if (c === "\u221E") { i++; type = "infinity"; digits = true; }
      else if (c === "," && digits) { i++; type = "group"; }
      else if (c === "." && digits) { i++; type = "decimal"; point = true; }
      else if (c === "-" || c === "+" || c === "%") { i++; type = c === "-" ? "minusSign" : c === "+" ? "plusSign" : "percentSign"; }
      else if (c === "(" || c === ")" || c === " " || c === "\u00A0") i++;
      else {
        while (i < s.length && !"0123456789-+%() \u00A0\u221E".includes(s.charAt(i))) i++;
        type = digits && this.__compact !== "" ? "compact" : "currency";
      }
      out.push({ type, value: s.slice(from, i) });
    }
    if (around[1].startsWith(" ")) out.push({ type: "literal", value: " " });
    if (around[1] !== "") out.push({ type: "unit", value: around[1].trimStart() });
    return out;
  }
  resolvedOptions(): { locale: string; numberingSystem: string; style: string; currency?: string; currencyDisplay?: string; currencySign?: string; unit?: string; unitDisplay?: string; minimumIntegerDigits: number; minimumFractionDigits?: number; maximumFractionDigits?: number; minimumSignificantDigits?: number; maximumSignificantDigits?: number; useGrouping: unknown; notation: string; compactDisplay?: string; signDisplay: string; roundingIncrement: number; roundingMode: string; roundingPriority: string; trailingZeroDisplay: string } {
    const compact = this.__compact !== "", own = compact && this.__most < 0 && this.__mostAll < 0;
    const out: { locale: string; numberingSystem: string; style: string; currency?: string; currencyDisplay?: string; currencySign?: string; unit?: string; unitDisplay?: string; minimumIntegerDigits: number; minimumFractionDigits?: number; maximumFractionDigits?: number; minimumSignificantDigits?: number; maximumSignificantDigits?: number; useGrouping: unknown; notation: string; compactDisplay?: string; signDisplay: string; roundingIncrement: number; roundingMode: string; roundingPriority: string; trailingZeroDisplay: string } = {
      locale: this.__locale, numberingSystem: "latn", style: this.__style, minimumIntegerDigits: this.__whole, useGrouping: this.__groups ? (compact ? "min2" : "auto") : false,
      notation: compact ? "compact" : "standard", signDisplay: this.__sign, roundingIncrement: 1, roundingMode: "halfExpand", roundingPriority: own ? "morePrecision" : "auto", trailingZeroDisplay: "auto",
    };
    if (this.__style === "currency") { out.currency = this.__currency; out.currencyDisplay = this.__as; out.currencySign = this.__accounting ? "accounting" : "standard"; }
    if (this.__unit !== "") { out.unit = this.__unit; out.unitDisplay = this.__unitShown; }
    if (this.__mostAll < 0) { out.minimumFractionDigits = this.__least; out.maximumFractionDigits = Math.max(this.__most, 0); }
    if (this.__mostAll >= 0 || own) { out.minimumSignificantDigits = own ? 1 : this.__leastAll; out.maximumSignificantDigits = own ? 2 : this.__mostAll; }
    if (compact) out.compactDisplay = this.__compact;
    return out;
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
  __format(value: unknown): string {
    const text = this.__plain(value);
    return this.__unit === "" ? text : this.__form(text).replace("#", text);
  }
  __form(text: string): string { return text === "1" || text === "-1" || text === "+1" ? this.__around[0] : this.__around[this.__around.length - 1]; }
  __plain(value: unknown): string {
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
  __era: string;
  __half: boolean;
  // Whether the parts are marked.
  __marks: boolean = false;
  // `needs` is which parts there are if the options name none of them: 1 the
  // date, 2 the time, 3 both; for 5 and 6 that is asked of the date and of the
  // time alone.
  format: (value?: unknown) => string;
  constructor(locales?: unknown, options?: unknown, needs: number = 1) {
    this.format = (value?: unknown): string => this.__format(value);
    this.__locale = __localeOf(locales, 2);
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
    this.__era = __choice(options, "era", "narrow short long");
    for (const n of ["dayPeriod", "calendar", "numberingSystem"]) {
      const v = __option(options, n);
      if (v !== undefined && !(n === "calendar" && v === "gregory") && !(n === "numberingSystem" && v === "latn")) throw new RangeError("the option " + n + " is not supported yet");
    }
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
    const on = this.__marks, full = at.__part(0), before = this.__era !== "" && full <= 0;
    const number = (type: string, n: number, how: string): string => __part(on, type, how === "" ? "" : how === "2-digit" ? __pad(n % 100, 2) : "" + n);
    const y = number("year", before ? 1 - full : full, year), d = number("day", at.__part(2), day), m = at.__part(1);
    const eras = this.__era === "" ? "" : ja ? (before ? (this.__era === "narrow" ? "BC" : "紀元前") : this.__era === "narrow" ? "AD" : "西暦") : (before ? "B,BC,Before Christ" : "A,AD,Anno Domini").split(",")[this.__era === "narrow" ? 0 : this.__era === "short" ? 1 : 2];
    const era = __part(on, "era", eras);
    const words = month === "long" || month === "short" || month === "narrow";
    const name = (all: string, i: number, how: string): string => { const n = all.split(" ")[i]; return how === "long" ? n : n.slice(0, how === "narrow" ? 1 : 3); };
    if (ja) {
      const w = __part(on, "weekday", weekday === "" ? "" : "日月火水木金土".charAt(at.__part(3)) + (weekday === "long" ? "曜日" : ""));
      let text = "";
      if (words) text = (y === "" ? "" : y + "年") + number("month", m + 1, "numeric") + "月" + (d === "" ? "" : d + "日");
      else if (month === "") text = (y === "" ? "" : y + "年") + (d === "" ? "" : d + "日");
      else {
        const parts: string[] = [];
        for (const p of [y, number("month", m + 1, month), d]) if (p !== "") parts.push(p);
        text = parts.length === 1 ? parts[0] + "月" : parts.join("/");
      }
      text = era + text;
      return text === "" || w === "" ? text + w : d === "" ? text + " " + w : weekday === "long" ? text + w : text + "(" + w + ")";
    }
    const w = __part(on, "weekday", weekday === "" ? "" : name(__DAYS_LONG, at.__part(3), weekday));
    let text = "";
    if (words) {
      text = __part(on, "month", name(__MONTHS_LONG, m, month)) + (d === "" ? "" : " " + d);
      if (y !== "") text += (d === "" ? " " : ", ") + y;
    } else {
      const parts: string[] = [];
      for (const p of [number("month", m + 1, month), d, y]) if (p !== "") parts.push(p);
      text = parts.join("/");
      if (month === "" && d !== "" && w !== "" && y === "") return d + " " + w;
    }
    if (era !== "") text = text === "" ? era : text + " " + era;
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
    const parts: string[] = [], on = this.__marks;
    if (hour !== "") parts.push(__part(on, "hour", hour === "2-digit" || (!this.__half && !ja) ? __pad(shown, 2) : "" + shown));
    if (minute !== "") parts.push(__part(on, "minute", hour !== "" || second !== "" || minute !== "numeric" && hour !== "" ? __pad(at.__part(5), 2) : "" + at.__part(5)));
    if (second !== "" || this.__fraction > 0) {
      let s = __part(on, "second", parts.length > 0 ? __pad(at.__part(6), 2) : "" + at.__part(6));
      if (this.__fraction > 0) s += "." + __part(on, "fractionalSecond", __pad(at.__part(7), 3).slice(0, this.__fraction));
      parts.push(s);
    }
    let text = parts.join(":");
    if (hour !== "" && this.__half) text = ja ? __part(on, "dayPeriod", h < 12 ? "午前" : "午後") + __part(on, "hour", __pad(h % 12, hour === "2-digit" ? 2 : 1)) + text.slice(parts[0].length) : text + " " + __part(on, "dayPeriod", h < 12 ? "AM" : "PM");
    if (ja && parts.length === 1) text += hour !== "" ? "時" : minute !== "" ? "分" : "秒";
    if (named !== "") {
      const tokyo = this.__zone !== "UTC";
      if (ja) text = named === "long" && style !== "" ? text.replace(":", "時").replace(":", "分") + "秒 " + __part(on, "timeZoneName", tokyo ? "日本標準時" : "協定世界時") : text + " " + __part(on, "timeZoneName", named === "long" ? (tokyo ? "日本標準時" : "協定世界時") : tokyo ? "JST" : "UTC");
      else text += " " + __part(on, "timeZoneName", named === "long" ? (tokyo ? "Japan Standard Time" : "Coordinated Universal Time") : tokyo ? "GMT+9" : "UTC");
    }
    return text;
  }
  static supportedLocalesOf(of: unknown): string[] { return __supportedOf(of); }
  formatToParts(value?: unknown): { type: string; value: string }[] {
    this.__marks = true;
    let text = "";
    try { text = this.__format(value); } finally { this.__marks = false; }
    return __partsOf(text);
  }
  resolvedOptions(): { locale: string; calendar: string; numberingSystem: string; timeZone: string; hourCycle?: string; hour12?: boolean; weekday?: string; era?: string; year?: string; month?: string; day?: string; hour?: string; minute?: string; second?: string; fractionalSecondDigits?: number; timeZoneName?: string; dateStyle?: string; timeStyle?: string } {
    const out: { locale: string; calendar: string; numberingSystem: string; timeZone: string; hourCycle?: string; hour12?: boolean; weekday?: string; era?: string; year?: string; month?: string; day?: string; hour?: string; minute?: string; second?: string; fractionalSecondDigits?: number; timeZoneName?: string; dateStyle?: string; timeStyle?: string } = { locale: this.__locale, calendar: "gregory", numberingSystem: "latn", timeZone: this.__zone };
    if (this.__hour !== "" || this.__time !== "") { out.hourCycle = this.__half ? (this.__ja ? "h11" : "h12") : "h23"; out.hour12 = this.__half; }
    if (this.__weekday !== "") out.weekday = this.__weekday;
    if (this.__era !== "") out.era = this.__era;
    if (this.__year !== "") out.year = this.__year;
    if (this.__month !== "") out.month = this.__ja && this.__month !== "2-digit" ? "numeric" : this.__month;
    if (this.__day !== "") out.day = this.__day;
    const several = (this.__hour !== "" ? 1 : 0) + (this.__minute !== "" ? 1 : 0) + (this.__second !== "" ? 1 : 0) > 1;
    if (this.__hour !== "") out.hour = !this.__half && !this.__ja ? "2-digit" : this.__hour;
    if (this.__minute !== "") out.minute = several ? "2-digit" : this.__minute;
    if (this.__second !== "") out.second = several ? "2-digit" : this.__second;
    if (this.__fraction > 0) out.fractionalSecondDigits = this.__fraction;
    if (this.__named !== "") out.timeZoneName = this.__named;
    if (this.__date !== "") out.dateStyle = this.__date;
    if (this.__time !== "") out.timeStyle = this.__time;
    return out;
  }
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
  __type: string;
  __locale: string;
  constructor(locales?: unknown, options?: unknown) {
    this.__ja = __localeOf(locales).startsWith("ja");
    this.__style = __choice(options, "style", "long short narrow") || "long";
    const type = __choice(options, "type", "conjunction disjunction unit");
    this.__type = type || "conjunction";
    this.__locale = __localeOf(locales);
    this.__word = type === "disjunction" ? "or" : this.__style === "long" ? "and" : this.__style === "short" ? "&" : "";
  }
  static supportedLocalesOf(of: unknown): string[] { return __supportedOf(of); }
  resolvedOptions(): { locale: string; type: string; style: string } { return { locale: this.__locale, type: this.__type, style: this.__style }; }
  format(list: unknown): string { return this.__joined(list, false); }
  formatToParts(list: unknown): { type: string; value: string }[] { return __partsOf(this.__joined(list, true)); }
  __joined(list: unknown, on: boolean): string {
    const all: string[] = [];
    for (const x of __itemsOf(list)) all.push(__part(on, "element", __text(x)));
    const n = all.length;
    if (this.__type === "unit") return all.join(this.__style === "narrow" ? (this.__ja ? "" : " ") : this.__ja ? " " : ", ");
    if (n < 2) return n === 0 ? "" : all[0];
    if (this.__ja) return this.__word === "or" ? all.slice(0, n - 1).join("、") + "、または" + all[n - 1] : all.join("、");
    const word = this.__word === "" ? "" : this.__word + " ";
    if (n === 2) return all[0] + (word === "" ? ", " : " " + word) + all[1];
    return all.slice(0, n - 1).join(", ") + ", " + word + all[n - 1];
  }
}

class __Intl_RelativeTimeFormat {
  __locale: string;
  __ja: boolean;
  __style: string;
  __auto: boolean;
  __number: __Intl_NumberFormat;
  constructor(locales?: unknown, options?: unknown) {
    this.__locale = __localeOf(locales);
    this.__ja = this.__locale.startsWith("ja");
    this.__style = __choice(options, "style", "long short narrow") || "long";
    this.__auto = __choice(options, "numeric", "always auto") === "auto";
    this.__number = new __Intl_NumberFormat(this.__locale);
  }
  static supportedLocalesOf(of: unknown): string[] { return __supportedOf(of); }
  resolvedOptions(): { locale: string; style: string; numeric: string; numberingSystem: string } { return { locale: this.__locale, style: this.__style, numeric: this.__auto ? "auto" : "always", numberingSystem: "latn" }; }
  // What is around the number: the text before and after it, or one text.
  __around(value: unknown, unit: unknown, by: string): string[] {
    const n = __asNumber(value), given = __text(unit), name = given.endsWith("s") ? given.slice(0, given.length - 1) : given;
    const at = ["second", "minute", "hour", "day", "week", "month", "quarter", "year"].indexOf(name);
    if (at < 0) throw new RangeError("Invalid unit argument for Intl.RelativeTimeFormat.prototype." + by + "() '" + given + "'");
    if (!(Math.abs(n) < Infinity)) throw new RangeError("Value need to be finite number for Intl.RelativeTimeFormat.prototype." + by + "()");
    const past = n < 0 || (n === 0 && 1 / n < 0), long = this.__style === "long", narrow = this.__style === "narrow";
    if (this.__ja) {
      if (this.__auto) {
        if (n === 0) return ["今,1 分以内,1 時間以内,今日,今週,今月,今四半期,今年".split(",")[at]];
        if (at > 2 && n === -1) return ["昨日,先週,先月,前四半期,昨年".split(",")[at - 3]];
        if (at > 2 && n === 1) return ["明日,来週,来月,翌四半期,来年".split(",")[at - 3]];
        if (at === 3 && Math.abs(n) === 2) return [n < 0 ? "一昨日" : "明後日"];
      }
      return ["", (narrow ? "" : " ") + "秒,分,時間,日,週間,か月,四半期,年".split(",")[at] + (past ? "前" : "後")];
    }
    if (this.__auto && (n === 0 || (at > 2 && Math.abs(n) === 1))) {
      if (n === 0 && at === 0) return ["now"];
      if (at === 3) return [n === 0 ? "today" : n < 0 ? "yesterday" : "tomorrow"];
      return [(n === 0 ? "this " : n < 0 ? "last " : "next ") + (long || at < 3 ? name : "wk.,mo.,qtr.,yr.".split(",")[at - 4])];
    }
    const one = Math.abs(n) === 1;
    const word = long || (at === 3 && !narrow) ? " " + name + (one ? "" : "s") : narrow ? "s,m,h,d,w,mo,q,y".split(",")[at] : " " + (at === 6 && !one ? "qtrs." : "sec.,min.,hr.,,wk.,mo.,qtr.,yr.".split(",")[at]);
    return past ? ["", word + " ago"] : ["in ", word];
  }
  format(value: unknown, unit: unknown): string {
    const around = this.__around(value, unit, "format");
    return around.length === 1 ? around[0] : around[0] + this.__number.__format(Math.abs(__asNumber(value))) + around[1];
  }
  formatToParts(value: unknown, unit: unknown): { type: string; value: string; unit?: string }[] {
    const around = this.__around(value, unit, "formatToParts"), out: { type: string; value: string; unit?: string }[] = [];
    if (around[0] !== "") out.push({ type: "literal", value: around[0] });
    if (around.length === 1) return out;
    const given = __text(unit), name = given.endsWith("s") ? given.slice(0, given.length - 1) : given;
    for (const p of this.__number.formatToParts(Math.abs(__asNumber(value)))) out.push({ type: p.type, value: p.value, unit: name });
    out.push({ type: "literal", value: around[1] });
    return out;
  }
}

class __Intl_Locale {
  language: string;
  region: string | undefined;
  baseName: string;
  __all: string;
  constructor(of: unknown) {
    if (typeof of !== "string" && !(of instanceof __Intl_Locale)) throw new TypeError("First argument to Intl.Locale constructor can't be empty or missing");
    this.baseName = __localeOf(__text(of));
    this.__all = __localeOf(__text(of), 2);
    const all = this.baseName.split("-");
    this.language = all[0];
    this.region = all.length > 1 ? all[1] : undefined;
  }
  toString(): string { return this.__all; }
  getWeekInfo(): { firstDay: number; weekend: number[] } { return { firstDay: 7, weekend: [6, 7] }; }
}

class __Intl_Collator {
  __numeric: boolean;
  __how: string;
  compare: (a: unknown, b: unknown) => number;
  constructor(locales?: unknown, options?: unknown) {
    __localeOf(locales);
    this.__numeric = __truthy(__option(options, "numeric"));
    const how = __choice(options, "sensitivity", "base accent case variant");
    this.__how = how;
    this.compare = (a: unknown, b: unknown): number => this.__compare(__text(a), __text(b));
  }
  __compare(a: string, b: string): number {
    const x = new __Collated(a), y = new __Collated(b), how = this.__how;
    const first = this.__numeric ? this.__numbers(x.letters, y.letters) : __firstOther(x.letters, y.letters);
    if (first !== 0 || how === "base") return first;
    // Accents, then case, decide only between strings that are else the same.
    const accents = how === "case" ? 0 : __firstOther(x.accents, y.accents);
    return accents !== 0 || how === "accent" ? accents : __firstOther(x.forms, y.forms);
  }
  // As `__firstOther`, but each number in the texts counts as one letter.
  __numbers(x: number[], y: number[]): number {
    const zero = __asciiRank(48), digit = (s: number[], i: number): boolean => i < s.length && s[i] >= zero && s[i] <= zero + 9;
    let i = 0, j = 0;
    while (i < x.length && j < y.length) {
      if (digit(x, i) && digit(y, j)) {
        while (i < x.length && x[i] === zero) i++;
        while (j < y.length && y[j] === zero) j++;
        let p = i, q = j;
        while (digit(x, p)) p++;
        while (digit(y, q)) q++;
        if (p - i !== q - j) return p - i < q - j ? -1 : 1;
        for (; i < p; i++, j++) if (x[i] !== y[j]) return x[i] < y[j] ? -1 : 1;
        continue;
      }
      if (x[i] !== y[j]) return x[i] < y[j] ? -1 : 1;
      i++;
      j++;
    }
    return i < x.length ? 1 : j < y.length ? -1 : 0;
  }
}

type __Intl_NumberFormatOptions = unknown;
type __Intl_DateTimeFormatOptions = unknown;
type __Intl_CollatorOptions = unknown;
type __Intl_PluralRulesOptions = unknown;
type __Intl_ListFormatOptions = unknown;
type __Intl_RelativeTimeFormatOptions = unknown;
type __Intl_RelativeTimeFormatUnit = string;
type __Intl_DateTimeFormatPart = { type: string; value: string };
type __Intl_NumberFormatPart = { type: string; value: string };

// `x.toLocaleString(locales, options)` and the two of dates; see `needs`.
function __toLocale(x: unknown, needs: number, locales?: unknown, options?: unknown): string {
  if (x instanceof Date) return x.__time !== x.__time ? "Invalid Date" : new __Intl_DateTimeFormat(locales, options, needs).format(x);
  const kind = __kind(x);
  if (kind < 2) throw new TypeError("Cannot read properties of " + (kind === 0 ? "null" : "undefined") + " (reading 'toLocaleString')");
  if (needs !== 3) throw new TypeError("x.toLocale" + (needs === 5 ? "Date" : "Time") + "String is not a function");
  if (typeof x === "number") return new __Intl_NumberFormat(locales, options).format(x);
  // For programs with classes that have a `toLocaleString`.
  //%y if (kind > 6) return __text((x as any).toLocaleString(locales, options));
  //%n if (x instanceof __BigInt) { if (options === undefined) return x.toLocaleString(); throw new TypeError("options for the format of a bigint are not supported yet"); }
  if (kind !== 6) return __text(x);
  let out = "";
  for (let i = 0; i < __size(x); i++) {
    const v = __valueAt(x, i);
    out += (i > 0 ? "," : "") + (v === undefined || v === null ? "" : __toLocale(v, 3, locales, options));
  }
  return out;
}
function __localeCompare(a: unknown, b: unknown, locales?: unknown, options?: unknown): number { return new __Intl_Collator(locales, options).__compare(__text(a), __text(b)); }

// The characters that people see as one: UAX #29, extended grapheme clusters.
// The classes: 1 CR, 2 LF, 3 Control, 4 Extend, 5 ZWJ, 6 Regional_Indicator,
// 7 Prepend, 8 SpacingMark, 9 L, 10 V, 11 T, 12 LVT, 13 a picture, 14 a
// consonant that a linker can join, 15 a linker, 16 Extend that no conjunct
// has, 17 LV.
class __Clusters {
  ends: number[] = [];
  classes: number[] = [];
  constructor() {
    const table = __clusterTable();
    let at = 0, n = 0, end = true;
    for (let i = 0; i < table.length; i++) {
      const c = table.charCodeAt(i);
      if (c !== 44) { n = n * 36 + (c < 58 ? c - 48 : c - 87); continue; }
      if (end) { at += n; this.ends.push(at); } else this.classes.push(n);
      end = !end;
      n = 0;
    }
  }
  of(c: number): number {
    if (c >= 0x20 && c < 0x7f) return 0;
    if (c >= 0xac00 && c <= 0xd7a3) return (c - 0xac00) % 28 === 0 ? 17 : 12;
    let low = 0, high = this.ends.length - 1;
    while (low < high) {
      const mid = (low + high) >> 1;
      if (c < this.ends[mid]) high = mid; else low = mid + 1;
    }
    return this.classes[low];
  }
  // Where the cluster that starts at `from` ends.
  end(s: string, from: number): number {
    let c = s.codePointAt(from) as number, at = from + (c > 0xffff ? 2 : 1), was = this.of(c);
    let flags = was === 6 ? 1 : 0, picture = was === 13, joined = false, consonant = was === 14, linked = false;
    while (at < s.length) {
      c = s.codePointAt(at) as number;
      const now = this.of(c);
      if (was === 1 ? now !== 2 : was === 2 || was === 3 || (now >= 1 && now <= 3)) return at;
      let on = was === 1 || was === 7;
      if (now === 4 || now === 5 || now === 8 || now === 15 || now === 16) on = true;
      else if (was === 9) on ||= now === 9 || now === 10 || now === 17 || now === 12;
      else if (was === 17 || was === 10) on ||= now === 10 || now === 11;
      else if (was === 12 || was === 11) on ||= now === 11;
      if (now === 6 && was === 6 && flags % 2 === 1) on = true;
      if (now === 13 && joined) on = true;
      if (now === 14 && linked) on = true;
      if (!on) return at;
      flags = now === 6 ? flags + 1 : 0;
      joined = now === 5 && picture;
      if (now === 13) picture = true;
      else if (now !== 4 && now !== 15 && now !== 16) picture = false;
      if (now === 14) { consonant = true; linked = false; }
      else if (now === 15) linked = consonant;
      else if (now !== 4 && now !== 5) { consonant = false; linked = false; }
      was = now;
      at += c > 0xffff ? 2 : 1;
    }
    return at;
  }
}
let __clusters: __Clusters | null = null;
type __Segment = { segment: string; index: number; input: string };
class __SegmentIterator extends __Iterator<__Segment> {
  s: string;
  at: number = 0;
  end: number = 0;
  constructor(s: string) { super(); this.s = s; }
  __more(): boolean {
    this.at = this.end;
    if (this.at >= this.s.length) return false;
    this.end = (__clusters as __Clusters).end(this.s, this.at);
    return true;
  }
  __value(): __Segment { return { segment: this.s.slice(this.at, this.end), index: this.at, input: this.s }; }
}
class __Segments extends __Iterable<__Segment> {
  __s: string;
  constructor(s: string) { super(); this.__s = s; }
  containing(at?: unknown): __Segment | undefined {
    const i = at === undefined ? 0 : Math.trunc(Number(at)) || 0;
    if (i < 0 || i >= this.__s.length) return undefined;
    for (const x of this) if (i < x.index + x.segment.length) return x;
    return undefined;
  }
  [Symbol.iterator](): __Iterator<__Segment> { return new __SegmentIterator(this.__s); }
}
class __Intl_Segmenter {
  __locale: string;
  constructor(locales?: unknown, options?: unknown) {
    const first = Array.isArray(locales) ? (locales as unknown[])[0] : locales;
    this.__locale = first === undefined ? __localeOf(undefined) : __text(first);
    const by = __choice(options, "granularity", "grapheme word sentence");
    if (by === "word" || by === "sentence") throw new Error("Intl.Segmenter does not support the granularity " + by + " yet");
    if (__clusters === null) __clusters = new __Clusters();
  }
  static supportedLocalesOf(of: unknown): string[] { return Array.isArray(of) ? (of as unknown[]).map((x) => __text(x)) : [__text(of)]; }
  resolvedOptions(): { locale: string; granularity: string } { return { locale: this.__locale, granularity: "grapheme" }; }
  segment(input?: unknown): __Segments { return new __Segments(__text(input)); }
}

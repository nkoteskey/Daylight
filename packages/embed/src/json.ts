/**
 * A strict JSON reader that keeps what `JSON.parse` throws away.
 *
 * Daylight canonicalizes JSON *as received* (ADR-0004), and the Rust
 * reference (`daylight-protocol::canonical`) decides number validity from
 * the parsed `serde_json::Number`, which remembers whether a literal was
 * an integer or a float and rejects anything outside ±2^53. `JSON.parse`
 * silently rounds `9007199254740993` to `9007199254740992`, so a verifier
 * built on it would accept a record Rust rejects. This reader keeps the
 * number's source text so `jcs.ts` can apply the Rust rule exactly.
 *
 * It also matches serde_json on the two other places JS parsers differ:
 * duplicate keys (last value wins — `serde_json::Map::insert` overwrites)
 * and lone surrogate escapes (`"\ud800"` is rejected, as serde_json
 * rejects it when reading into a `String`).
 */

/** A JSON number with its source text preserved. */
export class JsonNumber {
  constructor(readonly source: string) {}
  /** The literal was written as an integer (no `.`, `e` or `E`). */
  get isIntegerLiteral(): boolean {
    return !/[.eE]/.test(this.source);
  }
  toString(): string {
    return this.source;
  }
}

/** The value tree produced by {@link parseJson}. */
export type JsonValue =
  | null
  | boolean
  | string
  | JsonNumber
  | JsonValue[]
  | { [key: string]: JsonValue };

/** Thrown for malformed input. */
export class JsonSyntaxError extends Error {
  constructor(
    message: string,
    readonly offset: number,
  ) {
    super(`${message} at offset ${offset}`);
    this.name = "JsonSyntaxError";
  }
}

const WS = new Set([0x20, 0x09, 0x0a, 0x0d]);

/** Parse a complete JSON text. Trailing non-whitespace is an error. */
export function parseJson(text: string): JsonValue {
  const p = new Parser(text);
  p.skipWs();
  const v = p.value();
  p.skipWs();
  if (p.i !== text.length) throw new JsonSyntaxError("trailing characters", p.i);
  return v;
}

class Parser {
  i = 0;
  constructor(readonly s: string) {}

  fail(msg: string): never {
    throw new JsonSyntaxError(msg, this.i);
  }

  skipWs(): void {
    while (this.i < this.s.length && WS.has(this.s.charCodeAt(this.i))) this.i++;
  }

  value(depth = 0): JsonValue {
    if (depth > 512) this.fail("nesting too deep");
    const c = this.s[this.i];
    switch (c) {
      case "{":
        return this.object(depth);
      case "[":
        return this.array(depth);
      case '"':
        return this.string();
      case "t":
        return this.literal("true", true);
      case "f":
        return this.literal("false", false);
      case "n":
        return this.literal("null", null);
      default:
        if (c === "-" || (c !== undefined && c >= "0" && c <= "9")) return this.number();
        return this.fail(c === undefined ? "unexpected end of input" : `unexpected character ${JSON.stringify(c)}`);
    }
  }

  literal<T>(word: string, v: T): T {
    if (this.s.startsWith(word, this.i)) {
      this.i += word.length;
      return v;
    }
    return this.fail(`expected ${word}`);
  }

  number(): JsonNumber {
    const start = this.i;
    const s = this.s;
    if (s[this.i] === "-") this.i++;
    if (s[this.i] === "0") {
      this.i++;
    } else if (s[this.i] !== undefined && s[this.i]! >= "1" && s[this.i]! <= "9") {
      while (s[this.i] !== undefined && s[this.i]! >= "0" && s[this.i]! <= "9") this.i++;
    } else {
      this.fail("invalid number");
    }
    if (s[this.i] === ".") {
      this.i++;
      if (!(s[this.i] !== undefined && s[this.i]! >= "0" && s[this.i]! <= "9")) this.fail("invalid fraction");
      while (s[this.i] !== undefined && s[this.i]! >= "0" && s[this.i]! <= "9") this.i++;
    }
    if (s[this.i] === "e" || s[this.i] === "E") {
      this.i++;
      if (s[this.i] === "+" || s[this.i] === "-") this.i++;
      if (!(s[this.i] !== undefined && s[this.i]! >= "0" && s[this.i]! <= "9")) this.fail("invalid exponent");
      while (s[this.i] !== undefined && s[this.i]! >= "0" && s[this.i]! <= "9") this.i++;
    }
    return new JsonNumber(s.slice(start, this.i));
  }

  string(): string {
    const s = this.s;
    this.i++; // opening quote
    let out = "";
    let runStart = this.i;
    for (;;) {
      if (this.i >= s.length) this.fail("unterminated string");
      const code = s.charCodeAt(this.i);
      if (code === 0x22) {
        out += s.slice(runStart, this.i);
        this.i++;
        return out;
      }
      if (code < 0x20) this.fail("control character in string");
      if (code === 0x5c) {
        out += s.slice(runStart, this.i);
        this.i++;
        const e = s[this.i];
        this.i++;
        switch (e) {
          case '"':
            out += '"';
            break;
          case "\\":
            out += "\\";
            break;
          case "/":
            out += "/";
            break;
          case "b":
            out += "\b";
            break;
          case "f":
            out += "\f";
            break;
          case "n":
            out += "\n";
            break;
          case "r":
            out += "\r";
            break;
          case "t":
            out += "\t";
            break;
          case "u": {
            const hi = this.hex4();
            if (hi >= 0xd800 && hi <= 0xdbff) {
              // Must be followed by a low surrogate escape.
              if (s[this.i] === "\\" && s[this.i + 1] === "u") {
                this.i += 2;
                const lo = this.hex4();
                if (lo < 0xdc00 || lo > 0xdfff) this.fail("lone leading surrogate in hex escape");
                out += String.fromCharCode(hi, lo);
              } else {
                this.fail("lone leading surrogate in hex escape");
              }
            } else if (hi >= 0xdc00 && hi <= 0xdfff) {
              this.fail("lone trailing surrogate in hex escape");
            } else {
              out += String.fromCharCode(hi);
            }
            break;
          }
          default:
            this.fail("invalid escape");
        }
        runStart = this.i;
        continue;
      }
      // Unpaired raw surrogates cannot occur in well-formed UTF-8 input; a
      // JS string may still carry them if the caller decoded badly.
      if (code >= 0xd800 && code <= 0xdbff) {
        const next = s.charCodeAt(this.i + 1);
        if (!(next >= 0xdc00 && next <= 0xdfff)) this.fail("lone surrogate in string");
        this.i += 2;
        continue;
      }
      if (code >= 0xdc00 && code <= 0xdfff) this.fail("lone surrogate in string");
      this.i++;
    }
  }

  hex4(): number {
    const h = this.s.slice(this.i, this.i + 4);
    if (!/^[0-9a-fA-F]{4}$/.test(h)) this.fail("invalid \\u escape");
    this.i += 4;
    return parseInt(h, 16);
  }

  array(depth: number): JsonValue[] {
    this.i++;
    const out: JsonValue[] = [];
    this.skipWs();
    if (this.s[this.i] === "]") {
      this.i++;
      return out;
    }
    for (;;) {
      this.skipWs();
      out.push(this.value(depth + 1));
      this.skipWs();
      const c = this.s[this.i++];
      if (c === ",") continue;
      if (c === "]") return out;
      this.fail("expected , or ]");
    }
  }

  object(depth: number): { [key: string]: JsonValue } {
    this.i++;
    // A null-prototype object so keys like "__proto__" are plain data.
    const out: { [key: string]: JsonValue } = Object.create(null);
    this.skipWs();
    if (this.s[this.i] === "}") {
      this.i++;
      return out;
    }
    for (;;) {
      this.skipWs();
      if (this.s[this.i] !== '"') this.fail("expected string key");
      const k = this.string();
      this.skipWs();
      if (this.s[this.i++] !== ":") this.fail("expected :");
      this.skipWs();
      out[k] = this.value(depth + 1); // duplicate key: last wins, as serde_json
      this.skipWs();
      const c = this.s[this.i++];
      if (c === ",") continue;
      if (c === "}") return out;
      this.fail("expected , or }");
    }
  }
}

/** True for a JSON object node (not an array, not null). */
export function isJsonObject(v: JsonValue | undefined): v is { [key: string]: JsonValue } {
  return typeof v === "object" && v !== null && !Array.isArray(v) && !(v instanceof JsonNumber);
}

/**
 * Convert to plain JS data for callers that want ordinary values.
 * Numbers become JS numbers (lossy above 2^53 — only use after
 * canonicalization has already accepted the tree).
 */
export function toPlain(v: JsonValue): unknown {
  if (v instanceof JsonNumber) return Number(v.source);
  if (Array.isArray(v)) return v.map(toPlain);
  if (isJsonObject(v)) {
    const o: Record<string, unknown> = {};
    for (const k of Object.keys(v)) o[k] = toPlain(v[k]!);
    return o;
  }
  return v;
}

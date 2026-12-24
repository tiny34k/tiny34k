// QuickJS 宿主垫片：index.js 用到的 node/浏览器 API 最小实现。
// __brotli 由 Rust 注入（Vec<u8> 进出），EXTRACT_B64 由 Rust 注入。
var Ji = function (buf) { return new Uint8Array(__brotli(Array.from(buf))); };
var pc = function () { throw new Error("readFileSync not available"); };
function atob(s) {
  var chars = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  var out = "", buf = 0, bits = 0;
  for (var i = 0; i < s.length; i++) {
    var c = s[i];
    if (c === "=") break;
    var v = chars.indexOf(c);
    if (v < 0) continue;
    buf = (buf << 6) | v; bits += 6;
    if (bits >= 8) { bits -= 8; out += String.fromCharCode((buf >> bits) & 0xff); }
  }
  return out;
}
var Buffer = {
  from: function (x, enc) {
    if (typeof x === "string" && enc === "base64") {
      var bin = atob(x), u = new Uint8Array(bin.length);
      for (var i = 0; i < bin.length; i++) u[i] = bin.charCodeAt(i);
      return u;
    }
    if (typeof x === "string") { // utf8
      var bytes = [];
      for (var j = 0; j < x.length; j++) {
        var cp = x.codePointAt(j);
        if (cp > 0xffff) j++;
        if (cp < 0x80) bytes.push(cp);
        else if (cp < 0x800) bytes.push(0xc0 | (cp >> 6), 0x80 | (cp & 0x3f));
        else if (cp < 0x10000) bytes.push(0xe0 | (cp >> 12), 0x80 | ((cp >> 6) & 0x3f), 0x80 | (cp & 0x3f));
        else bytes.push(0xf0 | (cp >> 18), 0x80 | ((cp >> 12) & 0x3f), 0x80 | ((cp >> 6) & 0x3f), 0x80 | (cp & 0x3f));
      }
      return new Uint8Array(bytes);
    }
    return Uint8Array.from(x);
  },
  byteLength: function (s) { return Buffer.from(s).length; },
};
function URL(url, base) {
  var s = String(url);
  if (base && !/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(s)) {
    var b = new URL(base);
    if (s.startsWith("//")) s = b.protocol + s;
    else if (s.startsWith("/")) s = b.origin + s;
    else if (s.startsWith("?") || s.startsWith("#")) s = b.origin + b.pathname + s;
    else {
      var dir = b.pathname.replace(/[^/]*$/, "");
      s = b.origin + dir + s;
    }
  }
  var m = /^([a-zA-Z][a-zA-Z0-9+.-]*:)(?:\/\/([^/?#]*))?([^?#]*)(\?[^#]*)?(#.*)?$/.exec(s);
  if (!m) throw new TypeError("Invalid URL: " + s);
  this.protocol = m[1].toLowerCase();
  this.host = m[2] || "";
  this.hostname = this.host.split("@").pop().split(":")[0].toLowerCase();
  this.origin = this.protocol + "//" + this.host;
  var path = m[3] || (this.host ? "/" : "");
  // 归一化 . 与 .. 段
  var segs = [];
  for (var part of path.split("/")) {
    if (part === "..") segs.pop();
    else if (part !== ".") segs.push(part);
  }
  this.pathname = segs.join("/") || "/";
  if (path.endsWith("/") && !this.pathname.endsWith("/")) this.pathname += "/";
  this.search = m[4] || "";
  this.hash = m[5] || "";
  this.href = this.origin + this.pathname + this.search + this.hash;
}
URL.prototype.toString = function () { return this.href; };
var performance = { now: function () { return Date.now(); } };
function TextEncoder() {}
TextEncoder.prototype.encode = function (s) { return Buffer.from(String(s)); };

import { deflateSync } from "node:zlib";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const SIZE = 1024;

function crc32(buf) {
  let c;
  const table = [];
  for (let n = 0; n < 256; n++) {
    c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  let crc = 0xffffffff;
  for (const b of buf) crc = table[(crc ^ b) & 0xff] ^ (crc >>> 8);
  return (crc ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, "ascii"), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([len, body, crc]);
}

function png(rgba, width, height) {
  const raw = Buffer.alloc((width * 4 + 1) * height);
  for (let y = 0; y < height; y++) {
    raw[y * (width * 4 + 1)] = 0;
    rgba.copy(raw, y * (width * 4 + 1) + 1, y * width * 4, (y + 1) * width * 4);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(raw, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

const S = SIZE;
const buf = Buffer.alloc(S * S * 4);
const cx = S / 2;
const cy = S / 2;
const radius = S * 0.225;
for (let y = 0; y < S; y++) {
  for (let x = 0; x < S; x++) {
    const i = (y * S + x) * 4;
    const dx = x - S / 2 + 0.5;
    const dy = y - S / 2 + 0.5;
    const d = Math.hypot(dx, dy);
    const corner = S * 0.06;
    const pressed = Math.min(x, y, S - 1 - x, S - 1 - y);
    const outside = pressed < 0;
    const rounded =
      x < S * 0.18 && y < S * 0.18 ||
      x > S * 0.82 && y < S * 0.18 ||
      x < S * 0.18 && y > S * 0.82 ||
      x > S * 0.82 && y > S * 0.82;
    let bg = false;
    if (!outside) {
      if (!rounded) bg = true;
      else {
        const ccx = x < S / 2 ? S * 0.18 : S * 0.82;
        const ccy = y < S / 2 ? S * 0.18 : S * 0.82;
        bg = Math.hypot(x - ccx, y - ccy) < S * 0.18;
      }
    }
    const inRing = d > radius * 0.62 && d < radius;
    const dot = Math.hypot(dx + radius * 0.42, dy) < radius * 0.14;
    if (bg) {
      const t = (x + y) / (2 * S);
      buf[i] = Math.round(34 + 30 * t);
      buf[i + 1] = Math.round(96 + 40 * t);
      buf[i + 2] = Math.round(200 + 30 * t);
      buf[i + 3] = 255;
    }
    if (inRing || dot) {
      const edge = Math.min(d - radius * 0.62, radius - d);
      const a = Math.max(0, Math.min(1, edge / 2 + 0.5));
      buf[i] = 255;
      buf[i + 1] = 255;
      buf[i + 2] = 255;
      buf[i + 3] = Math.round(255 * a);
    }
  }
}

const out = "src-tauri/icons";
mkdirSync(out, { recursive: true });
mkdirSync(join(out, "icon.iconset"), { recursive: true });
writeFileSync(join(out, "icon.png"), png(buf, S, S));
const iconset = join(out, "icon.iconset");
const variants = [
  ["icon_16x16.png", 16],
  ["icon_16x16@2x.png", 32],
  ["icon_32x32.png", 32],
  ["icon_32x32@2x.png", 64],
  ["icon_128x128.png", 128],
  ["icon_128x128@2x.png", 256],
  ["icon_256x256.png", 256],
  ["icon_256x256@2x.png", 512],
  ["icon_512x512.png", 512],
  ["icon_512x512@2x.png", 1024],
];
console.log("generated", join(out, "icon.png"));
for (const [name, size] of variants) {
  console.log(name, size);
}

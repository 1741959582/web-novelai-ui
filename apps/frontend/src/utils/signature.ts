export interface ArtFont {
  id: string;
  label: string;
  family: string;
  dataUrl?: string;
  file?: string;
}

export interface SignRecord {
  id: string;
  name: string;
  kind: "png" | "text";
  image: string;
  text: string;
  font: string;
  color: string;
  stroke: boolean;
  createdAt: number;
}

export interface SignDraft {
  kind: "png" | "text";
  text: string;
  font: string;
  color: string;
  stroke: boolean;
}

export interface SignPlace {
  x: number;
  y: number;
  scale: number;
  opacity: number;
}

export interface SignDest {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface SignBox {
  x: number;
  y: number;
  w: number;
  h: number;
}

export const CHINESE_FONTS: ArtFont[] = [
  { id: "xingkai", label: "华文行楷", family: "STXingkai, 华文行楷, KaiTi, serif" },
  { id: "xinwei", label: "华文新魏", family: "STXinwei, 华文新魏, KaiTi, serif" },
  { id: "hupo", label: "华文琥珀", family: "STHupo, 华文琥珀, KaiTi, serif" },
  { id: "lishu", label: "华文隶书", family: "STLiti, 华文隶书, LiSu, serif" },
  { id: "caiyun", label: "华文彩云", family: "STCaiyun, 华文彩云, KaiTi, serif" },
  { id: "kaiti", label: "楷体", family: "KaiTi, 楷体, STKaiti, serif" },
  { id: "lisu", label: "隶书", family: "LiSu, 隶书, KaiTi, serif" },
  { id: "youyuan", label: "幼圆", family: "YouYuan, 幼圆, sans-serif" },
  { id: "shuti", label: "方正舒体", family: "FZShuTi, 方正舒体, KaiTi, serif" },
  { id: "yaoti", label: "方正姚体", family: "FZYaoTi, 方正姚体, KaiTi, serif" },
];

export const SCRIPT_FONTS: ArtFont[] = [
  { id: "script", label: "Segoe Script 手写", family: "Segoe Script, Gabriola, cursive" },
  { id: "segoe-print", label: "Segoe Print", family: "Segoe Print, cursive" },
  { id: "ink-free", label: "Ink Free", family: "Ink Free, cursive" },
  { id: "gabriola", label: "Gabriola 花体", family: "Gabriola, Palatino Linotype, serif" },
  { id: "mv-boli", label: "MV Boli", family: "MV Boli, cursive" },
];

export const SIGNATURE_FONTS: ArtFont[] = [
  { id: "great-vibes", label: "Great Vibes", family: "Great Vibes", file: "great-vibes.woff2" },
  { id: "allura", label: "Allura", family: "Allura", file: "allura.woff2" },
  { id: "alex-brush", label: "Alex Brush", family: "Alex Brush", file: "alex-brush.woff2" },
  { id: "sacramento", label: "Sacramento", family: "Sacramento", file: "sacramento.woff2" },
  { id: "pinyon-script", label: "Pinyon Script", family: "Pinyon Script", file: "pinyon-script.woff2" },
  { id: "italianno", label: "Italianno", family: "Italianno", file: "italianno.woff2" },
  { id: "arizonia", label: "Arizonia", family: "Arizonia", file: "arizonia.woff2" },
  { id: "rouge-script", label: "Rouge Script", family: "Rouge Script", file: "rouge-script.woff2" },
  { id: "monsieur-la-doulaise", label: "Monsieur La Doulaise", family: "Monsieur La Doulaise", file: "monsieur-la-doulaise.woff2" },
  { id: "mr-dafoe", label: "Mr Dafoe", family: "Mr Dafoe", file: "mr-dafoe.woff2" },
  { id: "mrs-saint-delafield", label: "Mrs Saint Delafield", family: "Mrs Saint Delafield", file: "mrs-saint-delafield.woff2" },
  { id: "imperial-script", label: "Imperial Script", family: "Imperial Script", file: "imperial-script.woff2" },
  { id: "birthstone", label: "Birthstone", family: "Birthstone", file: "birthstone.woff2" },
  { id: "mea-culpa", label: "Mea Culpa", family: "Mea Culpa", file: "mea-culpa.woff2" },
  { id: "style-script", label: "Style Script", family: "Style Script", file: "style-script.woff2" },
  { id: "windsong", label: "WindSong", family: "WindSong", file: "windsong.woff2" },
  { id: "lavishly-yours", label: "Lavishly Yours", family: "Lavishly Yours", file: "lavishly-yours.woff2" },
  { id: "passions-conflict", label: "Passions Conflict", family: "Passions Conflict", file: "passions-conflict.woff2" },
  { id: "tangerine", label: "Tangerine", family: "Tangerine", file: "tangerine.woff2" },
  { id: "parisienne", label: "Parisienne", family: "Parisienne", file: "parisienne.woff2" },
  { id: "euphoria-script", label: "Euphoria Script", family: "Euphoria Script", file: "euphoria-script.woff2" },
  { id: "qwigley", label: "Qwigley", family: "Qwigley", file: "qwigley.woff2" },
  { id: "ruthie", label: "Ruthie", family: "Ruthie", file: "ruthie.woff2" },
  { id: "bilbo-swash-caps", label: "Bilbo Swash Caps", family: "Bilbo Swash Caps", file: "bilbo-swash-caps.woff2" },
  { id: "inspiration", label: "Inspiration", family: "Inspiration", file: "inspiration.woff2" },
  { id: "ballet", label: "Ballet", family: "Ballet", file: "ballet.woff2" },
  { id: "square-peg", label: "Square Peg", family: "Square Peg", file: "square-peg.woff2" },
  { id: "meddon", label: "Meddon", family: "Meddon", file: "meddon.woff2" },
  { id: "cookie", label: "Cookie", family: "Cookie", file: "cookie.woff2" },
  { id: "grand-hotel", label: "Grand Hotel", family: "Grand Hotel", file: "grand-hotel.woff2" },
  { id: "yellowtail", label: "Yellowtail", family: "Yellowtail", file: "yellowtail.woff2" },
  { id: "satisfy", label: "Satisfy", family: "Satisfy", file: "satisfy.woff2" },
  { id: "dancing-script", label: "Dancing Script", family: "Dancing Script", file: "dancing-script.woff2" },
  { id: "marck-script", label: "Marck Script", family: "Marck Script", file: "marck-script.woff2" },
];

export const ART_FONTS: ArtFont[] = [
  { id: "ma-shan", label: "马善政楷书", family: "Ma Shan Zheng", file: "ma-shan-zheng.woff2" },
  { id: "mao-cao", label: "毛草", family: "Liu Jian Mao Cao", file: "liu-jian-mao-cao.woff2" },
  { id: "zhi-mang", label: "志莽行书", family: "Zhi Mang Xing", file: "zhi-mang-xing.woff2" },
  { id: "long-cang", label: "龙藏", family: "Long Cang", file: "long-cang.woff2" },
  { id: "zcool-kuai", label: "站酷快乐", family: "ZCOOL KuaiLe", file: "zcool-kuaile.woff2" },
  { id: "zcool-you", label: "站酷黄油", family: "ZCOOL QingKe HuangYou", file: "zcool-qingke-huangyou.woff2" },
  { id: "zcool-wei", label: "站酷小薇", family: "ZCOOL XiaoWei", file: "zcool-xiaowei.woff2" },
];

export const BUILTIN_FONTS: ArtFont[] = [...ART_FONTS, ...CHINESE_FONTS, ...SIGNATURE_FONTS, ...SCRIPT_FONTS];

const LATIN_FONT_IDS = new Set([...SIGNATURE_FONTS, ...SCRIPT_FONTS].map((font) => font.id));

export function fontCoversLatinOnly(font: ArtFont) {
  return LATIN_FONT_IDS.has(font.id);
}

const DB_NAME = "nai-sign";
const STORE = "kv";
const LIBRARY_KEY = "library";
const FONT_KEY = "fonts";
const installed = new Set<string>();

function openDb() {
  return new Promise<IDBDatabase>((resolve, reject) => {
    const request = indexedDB.open(DB_NAME, 1);
    request.onupgradeneeded = () => {
      const db = request.result;
      if (!db.objectStoreNames.contains(STORE)) db.createObjectStore(STORE);
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

function idbGet<T>(key: string) {
  return openDb().then((db) => new Promise<T | null>((resolve, reject) => {
    const request = db.transaction(STORE, "readonly").objectStore(STORE).get(key);
    request.onsuccess = () => resolve((request.result as T | undefined) ?? null);
    request.onerror = () => reject(request.error);
  }));
}

function plainClone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

function idbSet(key: string, value: unknown) {
  const stored = plainClone(value);
  return openDb().then((db) => new Promise<void>((resolve, reject) => {
    const tx = db.transaction(STORE, "readwrite");
    const request = tx.objectStore(STORE).put(stored, key);
    request.onerror = () => reject(request.error);
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
    tx.onabort = () => reject(tx.error || new Error("签名库没能写进去"));
  }));
}

export function loadSignLibrary() {
  return idbGet<SignRecord[]>(LIBRARY_KEY).then((items) => (Array.isArray(items) ? items : []));
}

export function writeSignLibrary(items: SignRecord[]) {
  return idbSet(LIBRARY_KEY, items.slice(0, 30));
}

export function loadCustomFonts() {
  return idbGet<ArtFont[]>(FONT_KEY).then((items) => (Array.isArray(items) ? items.filter((item) => item?.dataUrl && item.family) : []));
}

export function writeCustomFonts(items: ArtFont[]) {
  return idbSet(FONT_KEY, items.slice(0, 8));
}

export function fontFamilyCss(family: string) {
  const list = family.split(",").map((part) => {
    const name = part.trim();
    if (!name) return "";
    if (/^(serif|sans-serif|cursive|fantasy|monospace)$/i.test(name)) return name;
    return `"${name.replace(/"/g, "")}"`;
  }).filter(Boolean).join(", ");
  return list || "serif";
}

export function cssFont(family: string, size: number) {
  return `${Math.max(1, size)}px ${fontFamilyCss(family)}`;
}

export function loadImage(src: string) {
  return new Promise<HTMLImageElement>((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error("图片读不出来"));
    img.src = src;
  });
}

function fontSource(font: ArtFont) {
  if (font.dataUrl) return font.dataUrl;
  if (font.file) return new URL(`/fonts/sign/${font.file}`, window.location.origin).toString();
  return "";
}

export async function installFont(font: ArtFont) {
  const src = fontSource(font);
  if (!src || installed.has(font.family)) return;
  const buffer = await fetch(src).then((res) => {
    if (!res.ok) throw new Error("字体文件读不出来");
    return res.arrayBuffer();
  });
  const face = new FontFace(font.family, buffer);
  await face.load();
  document.fonts.add(face);
  installed.add(font.family);
}

export async function installBundledFonts() {
  await Promise.all(SIGNATURE_FONTS.map(async (font) => {
    try {
      await installFont(font);
    } catch {
      /* 缺文件时这款字用后面的手写体 */
    }
  }));
}

export async function installArtFonts() {
  await Promise.all(ART_FONTS.map(async (font) => {
    try {
      await installFont(font);
    } catch {
      /* 单款中文艺术字失败时，其余仍可用 */
    }
  }));
}

export async function shrinkDataUrl(src: string, maxEdge = 640) {
  const img = await loadImage(src);
  const scale = Math.min(1, maxEdge / Math.max(img.width, img.height, 1));
  if (scale === 1 && src.startsWith("data:image/png")) return src;
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(img.width * scale));
  canvas.height = Math.max(1, Math.round(img.height * scale));
  const ctx = canvas.getContext("2d");
  if (!ctx) return src;
  ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
  return canvas.toDataURL("image/png");
}

function strokeColor(hex: string) {
  const raw = hex.replace("#", "");
  if (raw.length < 6) return "rgba(0,0,0,0.72)";
  const r = Number.parseInt(raw.slice(0, 2), 16);
  const g = Number.parseInt(raw.slice(2, 4), 16);
  const b = Number.parseInt(raw.slice(4, 6), 16);
  if ([r, g, b].some((n) => Number.isNaN(n))) return "rgba(0,0,0,0.72)";
  const lum = 0.299 * r + 0.587 * g + 0.114 * b;
  return lum > 160 ? "rgba(0,0,0,0.75)" : "rgba(255,255,255,0.88)";
}

export function drawSignature(
  ctx: CanvasRenderingContext2D,
  dest: SignDest,
  mark: HTMLImageElement | null,
  draft: SignDraft,
  place: SignPlace,
) {
  const cx = dest.x + place.x * dest.w;
  const cy = dest.y + place.y * dest.h;
  ctx.save();
  ctx.globalAlpha = Math.min(1, Math.max(0.05, place.opacity));
  try {
    if (draft.kind === "png") {
      if (!mark?.width || !mark.height) return null;
      const width = Math.max(8, dest.w * place.scale);
      const height = width * (mark.height / mark.width);
      ctx.drawImage(mark, cx - width / 2, cy - height / 2, width, height);
      return { x: cx - width / 2, y: cy - height / 2, w: width, h: height };
    }
    const text = draft.text.trim();
    if (!text) return null;
    const fontSize = Math.max(8, dest.w * place.scale);
    ctx.font = cssFont(draft.font, fontSize);
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.lineJoin = "round";
    const spaced = ctx as CanvasRenderingContext2D & { letterSpacing?: string };
    if ("letterSpacing" in spaced) spaced.letterSpacing = `${Math.round(fontSize * 0.04)}px`;
    if (draft.stroke) {
      ctx.lineWidth = Math.max(1, fontSize * 0.08);
      ctx.strokeStyle = strokeColor(draft.color);
      ctx.strokeText(text, cx, cy);
    }
    ctx.fillStyle = draft.color || "#ffffff";
    ctx.fillText(text, cx, cy);
    const metrics = ctx.measureText(text);
    const ascent = metrics.actualBoundingBoxAscent || fontSize * 0.8;
    const descent = metrics.actualBoundingBoxDescent || fontSize * 0.2;
    return { x: cx - metrics.width / 2, y: cy - ascent, w: metrics.width, h: ascent + descent };
  } finally {
    ctx.restore();
  }
}

export async function renderSigned(baseUrl: string, mark: HTMLImageElement | null, draft: SignDraft, place: SignPlace) {
  const img = await loadImage(baseUrl);
  const canvas = document.createElement("canvas");
  canvas.width = img.width;
  canvas.height = img.height;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("画布还没准备好");
  ctx.drawImage(img, 0, 0);
  drawSignature(ctx, { x: 0, y: 0, w: img.width, h: img.height }, mark, draft, place);
  return canvas.toDataURL("image/png");
}

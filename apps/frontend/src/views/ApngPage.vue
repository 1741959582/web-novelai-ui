<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import {
  apngCoverWebp,
  apngDisguise,
  apngGif,
  apngGrain,
  apngOpenDir,
  apngRestore,
  apngStrip,
  censorApply,
  censorSavePng,
  censorDownload,
  censorOpenDir,
  censorStatus,
  fileCleanedImages,
  copyNumberedImages,
  copyImageFiles,
  pickImageFolder,
  pickImages,
  pickOutputDir,
  type CensorEngineInfo,
  type CensorStatus,
  type SavedImage,
} from "@/api/tauri";
import { useApngStore, type ApngItem, type ApngTab } from "@/stores/apng";
import {
  ART_FONTS,
  BUILTIN_FONTS,
  CHINESE_FONTS,
  SCRIPT_FONTS,
  SIGNATURE_FONTS,
  cssFont,
  drawSignature,
  fontCoversLatinOnly,
  fontFamilyCss,
  installArtFonts,
  installBundledFonts,
  installFont,
  loadCustomFonts,
  loadImage,
  loadSignLibrary,
  renderSigned,
  shrinkDataUrl,
  writeCustomFonts,
  writeSignLibrary,
  type ArtFont,
  type SignBox,
  type SignRecord,
} from "@/utils/signature";
import { useAppStore } from "@/stores/app";
import NaiIcon from "@/components/NaiIcon.vue";

const store = useApngStore();
const app = useAppStore();
const busy = ref(false);
type QueueImage = SavedImage & { sourcePath?: string; sourceDataUrl?: string; id: string; censored?: boolean; block?: number; grained?: boolean; signed?: boolean };
const extra = ref<QueueImage[]>([]);
const webpDelay = ref(60000);
const webpQuality = ref(100);
const webpDir = ref(localStorage.getItem("nai-webp-out-dir") || "");
const webpLog = ref("");
const webpCancel = ref(false);
const webpMenu = ref<{ x: number; y: number; item: ApngItem | null } | null>(null);
const metaActive = ref(0);
const metaPicked = ref<string[]>([]);
const QUEUE_DB = "nai-apng-queue";
const QUEUE_KEY = "session";
const COVER_KEY = "webp-cover";
const TAB_KEY = "nai-apng-tab";
let queueReady = false;
let queueTimer = 0;

let queueDb: Promise<IDBDatabase> | null = null;
let queueDatabase: IDBDatabase | null = null;

function openQueueDb() {
  if (!queueDb) {
    queueDb = new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open(QUEUE_DB, 1);
      request.onupgradeneeded = () => {
        if (!request.result.objectStoreNames.contains("kv")) request.result.createObjectStore("kv");
      };
      request.onsuccess = () => {
        queueDatabase = request.result;
        resolve(request.result);
      };
      request.onerror = () => {
        queueDb = null;
        reject(request.error);
      };
    });
  }
  return queueDb;
}

function writeQueueNow(value: { tab: string; active: number; picked: string[]; items: QueueImage[] } | null) {
  if (!queueDatabase) {
    void writeQueue(value);
    return;
  }
  const store = queueDatabase.transaction("kv", "readwrite").objectStore("kv");
  if (value?.items.length) store.put(value, QUEUE_KEY);
  else store.delete(QUEUE_KEY);
}

function writeQueue(value: { tab: string; active: number; picked: string[]; items: QueueImage[] } | null) {
  return openQueueDb().then((db) => new Promise<void>((resolve, reject) => {
    const tx = db.transaction("kv", "readwrite");
    const store = tx.objectStore("kv");
    if (value?.items.length) store.put(value, QUEUE_KEY);
    else store.delete(QUEUE_KEY);
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
  }));
}

function readQueue() {
  return openQueueDb().then((db) => new Promise<{ tab: string; active: number; picked: string[]; items: QueueImage[] } | null>((resolve, reject) => {
    const request = db.transaction("kv", "readonly").objectStore("kv").get(QUEUE_KEY);
    request.onsuccess = () => resolve(request.result || null);
    request.onerror = () => reject(request.error);
  }));
}

function writeWebpCover(value: { name: string; dataUrl: string } | null) {
  return openQueueDb().then((db) => new Promise<void>((resolve, reject) => {
    const tx = db.transaction("kv", "readwrite");
    const kv = tx.objectStore("kv");
    if (value?.dataUrl) kv.put(value, COVER_KEY);
    else kv.delete(COVER_KEY);
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
  }));
}

function readWebpCover() {
  return openQueueDb().then((db) => new Promise<{ name: string; dataUrl: string } | null>((resolve, reject) => {
    const request = db.transaction("kv", "readonly").objectStore("kv").get(COVER_KEY);
    request.onsuccess = () => resolve(request.result || null);
    request.onerror = () => reject(request.error);
  }));
}

function queueSnapshot() {
  return {
    tab: store.tab,
    active: metaActive.value,
    picked: [...metaPicked.value],
    items: extra.value.map((item) => ({
      id: item.id,
      path: item.path,
      sourcePath: item.sourcePath || item.path,
      dataUrl: item.dataUrl,
      sourceDataUrl: item.sourceDataUrl && item.sourceDataUrl !== item.dataUrl ? item.sourceDataUrl : "",
      censored: item.censored,
      block: item.block,
      grained: item.grained,
      signed: item.signed,
    })),
  };
}

function flushQueue() {
  if (!queueReady || !extra.value.length) return;
  localStorage.setItem(TAB_KEY, store.tab);
  window.clearTimeout(queueTimer);
  writeQueueNow(queueSnapshot());
}

function rememberQueue() {
  if (!queueReady || !extra.value.length) return;
  localStorage.setItem(TAB_KEY, store.tab);
  window.clearTimeout(queueTimer);
  queueTimer = window.setTimeout(() => {
    if (!extra.value.length) return;
    writeQueueNow(queueSnapshot());
  }, 0);
}

function isApngTab(tab: string | null | undefined): tab is ApngTab {
  return tab === "disguise" || tab === "gif" || tab === "webp" || tab === "restore" || tab === "meta" || tab === "mosaic" || tab === "noise" || tab === "sign";
}

async function restoreWebpCover() {
  if (store.webpCover?.dataUrl) return;
  try {
    const cover = await readWebpCover();
    if (cover?.dataUrl) store.webpCover = cover;
  } catch {
    /* 封面缓存读不到时保持空 */
  }
}

function isImageQueue(tab: string) {
  return tab === "meta" || tab === "mosaic" || tab === "noise" || tab === "sign";
}

function keepsQueue(tab: string) {
  return tab === "mosaic" || tab === "noise" || tab === "sign";
}

async function restoreQueue() {
  const tabOnOpen = store.tab;
  let saved: { tab: string; active: number; picked: string[]; items: QueueImage[] } | null = null;
  try {
    saved = await readQueue();
  } catch {
    saved = null;
  }
  queueReady = true;
  const keepOpenedTab = () => store.tab !== tabOnOpen || tabOnOpen !== "disguise";
  if (saved?.items?.length && !extra.value.length) {
    extra.value = saved.items.map((item) => ({
      ...item,
      sourcePath: item.sourcePath || item.path,
      sourceDataUrl: item.sourceDataUrl || item.dataUrl,
    }));
    metaActive.value = Math.min(saved.active || 0, extra.value.length - 1);
    metaPicked.value = (saved.picked || []).filter((id) => extra.value.some((item) => item.id === id));
    if (!keepOpenedTab() && isApngTab(saved.tab)) store.tab = saved.tab;
    await restoreWebpCover();
    app.status = `已恢复上次的 ${extra.value.length} 张，点清空才会丢掉`;
    return;
  }
  const savedTab = localStorage.getItem(TAB_KEY);
  if (!keepOpenedTab() && isApngTab(savedTab)) store.tab = savedTab;
  await restoreWebpCover();
}

function clearExtra() {
  extra.value = [];
  metaActive.value = 0;
  metaPicked.value = [];
  window.clearTimeout(queueTimer);
  writeQueueNow(null);
}

function reverseExtra() {
  if (extra.value.length < 2) return;
  const activeId = extra.value[Math.min(metaActive.value, extra.value.length - 1)]?.id;
  reviewDirty = false;
  reviewIndex = -1;
  extra.value = [...extra.value].reverse();
  const next = activeId ? extra.value.findIndex((item) => item.id === activeId) : 0;
  metaActive.value = next >= 0 ? next : 0;
  const current = extra.value[metaActive.value];
  if (current) metaPicked.value = [current.id];
  if (reviewOn.value) void loadReview();
  app.status = "已倒序";
}

function deleteCurrent() {
  if (!extra.value.length) return;
  const index = Math.min(metaActive.value, extra.value.length - 1);
  const item = extra.value[index];
  if (!item) return;
  reviewDirty = false;
  reviewIndex = -1;
  extra.value = extra.value.filter((file) => file.id !== item.id);
  if (!extra.value.length) {
    metaActive.value = 0;
    metaPicked.value = [];
    if (reviewOn.value) void closeReview();
    app.status = "已删除当前图片";
    return;
  }
  metaActive.value = Math.min(index, extra.value.length - 1);
  const current = extra.value[metaActive.value];
  metaPicked.value = current ? [current.id] : [];
  if (reviewOn.value) void loadReview();
  app.status = `已删除当前图片，还剩 ${extra.value.length} 张`;
}
const metaSorting = ref(false);
const dragFrom = ref(-1);
const dragOver = ref(-1);
let metaAnchor = 0;
let metaWasPicked = false;
let metaDownCtrl = false;
let metaDownShift = false;
const metaQueue = ref<HTMLElement | null>(null);
let metaPointer = -1;
let metaStartX = 0;
let metaStartY = 0;
let metaMoved = false;
const readyToFile = ref(false);
const saveDir = ref(localStorage.getItem("nai-clean-save-dir") || "");
const mosaicSaveDir = ref(localStorage.getItem("nai-mosaic-save-dir") || "");
const mosaicOutDir = ref(localStorage.getItem("nai-mosaic-out-dir") || "");
const saveDirLabel = computed(() => dirLabel(saveDir.value));
const mosaicSaveLabel = computed(() => dirLabel(mosaicSaveDir.value));
const mosaicOutLabel = computed(() => dirLabel(mosaicOutDir.value));

function dirLabel(path: string) {
  return path.split(/[/\\]/).filter(Boolean).pop() || path;
}
const coverPreview = ref("");
const frameIndex = ref(0);
const nameDraft = ref("");

const partOptions = [
  { id: "female_genital", label: "女性性器" },
  { id: "male_genital", label: "男性性器" },
  { id: "anus", label: "肛门" },
  { id: "xray", label: "透视" },
  { id: "nipple", label: "乳头" },
  { id: "female_genital_covered", label: "隔衣" },
  { id: "anus_covered", label: "肛门隔衣" },
  { id: "breast", label: "胸部" },
  { id: "buttocks", label: "臀部" },
  { id: "sex", label: "性交" },
];
const censorKey = "nai-censor-settings";
const censorEngines = ref<CensorEngineInfo[]>([]);
const defaultParts = ["female_genital", "male_genital", "anus", "xray"];
const censorParts = ref<string[]>([...defaultParts]);
const censorPrecise = ref(true);
const censorFace = ref(true);
const censorFaceMale = ref(false);
const censorShape = ref("fit");
const censorMode = ref("mosaic");
const censorDilate = ref(15);
const censorMosaicBlock = ref(16);
const censorBlurRadius = ref(16);
const faceReady = ref(false);
const censorDir = ref("");
const enginePref = ref<Record<string, { on: boolean; conf: number }>>({});
let censorReady = false;

function defaultEngineOn(id: string) {
  return id === "deepghs_s" || id.includes("ntd11") || id.includes("anime_nsfw");
}

function loadCensorPrefs() {
  try {
    const saved = JSON.parse(localStorage.getItem(censorKey) || "");
    if (Array.isArray(saved.parts) && saved.parts.length) censorParts.value = saved.parts;
    if (typeof saved.precise === "boolean") censorPrecise.value = saved.precise;
    if (typeof saved.faceGuard === "boolean") censorFace.value = saved.faceGuard;
    if (typeof saved.faceGuardMale === "boolean") censorFaceMale.value = saved.faceGuardMale;
    if (saved.shape) censorShape.value = saved.shape;
    if (saved.mode) censorMode.value = saved.mode;
    if (saved.dilate) censorDilate.value = saved.dilate;
    if (saved.mosaicBlock) censorMosaicBlock.value = saved.mosaicBlock;
    if (saved.blurRadius) censorBlurRadius.value = saved.blurRadius;
    if (saved.engines && typeof saved.engines === "object") enginePref.value = saved.engines;
  } catch {
    /* 第一次打开用和自动打码工具相同的默认值 */
  }
  censorReady = true;
}

function persistCensor() {
  if (!censorReady) return;
  localStorage.setItem(
    censorKey,
    JSON.stringify({
      engines: enginePref.value,
      parts: censorParts.value,
      precise: censorPrecise.value,
      faceGuard: censorFace.value,
      faceGuardMale: censorFaceMale.value,
      shape: censorShape.value,
      mode: censorMode.value,
      dilate: censorDilate.value,
      mosaicBlock: censorMosaicBlock.value,
      blurRadius: censorBlurRadius.value,
    }),
  );
}

function applyCensorStatus(status: CensorStatus) {
  faceReady.value = status.faceReady;
  censorDir.value = status.dir;
  const next = { ...enginePref.value };
  for (const engine of status.engines) {
    if (!next[engine.id]) {
      next[engine.id] = {
        on: defaultEngineOn(engine.id),
        conf: defaultEngineOn(engine.id) ? 0.4 : engine.defaultConf,
      };
    }
  }
  enginePref.value = next;
  censorEngines.value = status.engines;
}

async function refreshCensor() {
  try {
    applyCensorStatus(await censorStatus());
  } catch (error) {
    app.status = error instanceof Error ? error.message : String(error);
  }
}

async function openCensorDir() {
  try {
    await censorOpenDir();
  } catch (error) {
    app.status = error instanceof Error ? error.message : String(error);
  }
}

async function downloadCensor(id: string) {
  await run(async () => {
    app.status = "正在下载检测模型…";
    applyCensorStatus(await censorDownload(id));
    app.status = "模型已下载";
  });
}

function clampEffect(value: number, min: number, max: number, fallback: number) {
  const n = Math.round(Number(value));
  if (!Number.isFinite(n)) return fallback;
  return Math.min(max, Math.max(min, n));
}

function effectPixels() {
  return censorMode.value === "blur"
    ? clampEffect(censorBlurRadius.value, 1, 80, 16)
    : clampEffect(censorMosaicBlock.value, 2, 80, 16);
}

function resetCensorDefaults() {
  censorParts.value = [...defaultParts];
  censorPrecise.value = true;
  censorFace.value = true;
  censorFaceMale.value = false;
  censorShape.value = "fit";
  censorMode.value = "mosaic";
  censorDilate.value = 15;
  censorMosaicBlock.value = 16;
  censorBlurRadius.value = 16;
  const next = { ...enginePref.value };
  for (const engine of censorEngines.value) {
    next[engine.id] = {
      on: defaultEngineOn(engine.id),
      conf: defaultEngineOn(engine.id) ? 0.4 : engine.defaultConf,
    };
  }
  enginePref.value = next;
  app.status = "打码设置已恢复默认：马赛克颗粒 16 像素，模糊程度 16";
}

loadCensorPrefs();
watch(
  [censorParts, censorPrecise, censorFace, censorFaceMale, censorShape, censorMode, censorDilate, censorMosaicBlock, censorBlurRadius, enginePref],
  persistCensor,
  { deep: true },
);
watch(
  () => store.tab,
  (tab) => {
    if (tab === "mosaic") void refreshCensor();
  },
  { immediate: true },
);

const tabs = [
  { id: "disguise", label: "APNG伪装" },
  { id: "webp", label: "双帧WebP" },
  { id: "gif", label: "合成GIF" },
  { id: "restore", label: "还原真图" },
  { id: "meta", label: "清除元数据" },
  { id: "mosaic", label: "打马赛克" },
  { id: "noise", label: "添加杂色" },
  { id: "sign", label: "加签名" },
] as const;

const antiSwallow = ref(localStorage.getItem("nai-apng-anti-swallow") !== "0");
watch(antiSwallow, (on) => localStorage.setItem("nai-apng-anti-swallow", on ? "1" : "0"));

function rollSerial() {
  return String(Math.floor(Math.random() * 1000)).padStart(3, "0");
}

const grainAmount = ref(Math.min(80, Math.max(1, Number(localStorage.getItem("nai-grain-amount")) || 18)));
const grainSize = ref(Math.min(12, Math.max(1, Number(localStorage.getItem("nai-grain-size")) || 1)));
const grainColor = ref(localStorage.getItem("nai-grain-color") !== "0");
const grainSaveDir = ref(localStorage.getItem("nai-grain-save-dir") || "");
const grainSaveLabel = computed(() => dirLabel(grainSaveDir.value));

function readSignDraft() {
  try {
    const parsed = JSON.parse(localStorage.getItem("nai-sign-draft") || "null") as Record<string, unknown> | null;
    return parsed && typeof parsed === "object" ? parsed : {};
  } catch {
    return {};
  }
}

function clampSignScale(kind: "png" | "text", value: number) {
  if (kind === "png") return Math.min(0.85, Math.max(0.06, value));
  return Math.min(0.36, Math.max(0.025, value));
}

const savedSign = readSignDraft();
const signKind = ref<"png" | "text">(savedSign.kind === "png" ? "png" : "text");
const signText = ref(typeof savedSign.text === "string" ? savedSign.text : "");
const signFont = ref(typeof savedSign.font === "string" && savedSign.font ? savedSign.font : BUILTIN_FONTS[0].family);
const signColor = ref(typeof savedSign.color === "string" && savedSign.color ? savedSign.color : "#ffffff");
const signStroke = ref(savedSign.stroke !== false);
const signTextScale = ref(clampSignScale("text", Number(savedSign.textScale) || 0.09));
const signPngScale = ref(clampSignScale("png", Number(savedSign.pngScale) || 0.28));
const signOpacity = ref(Math.min(1, Math.max(0.15, Number(savedSign.opacity) || 0.92)));
const signX = ref(Math.min(1, Math.max(0, Number(savedSign.x) || 0.78)));
const signY = ref(Math.min(1, Math.max(0, Number(savedSign.y) || 0.9)));
const signName = ref(typeof savedSign.name === "string" ? savedSign.name : "");
const signPng = ref("");
const signPngName = ref("");
const signEditingId = ref("");
const signLibrary = ref<SignRecord[]>([]);
const customFonts = ref<ArtFont[]>([]);
const signSaveDir = ref(localStorage.getItem("nai-sign-save-dir") || "");
const signSaveLabel = computed(() => dirLabel(signSaveDir.value));
const signFonts = computed(() => [...BUILTIN_FONTS, ...customFonts.value]);
const fontMenu = ref(false);
const fontTick = ref(0);
const fontButton = ref<HTMLButtonElement | null>(null);
const fontMenuBox = ref({ top: "0px", left: "0px", width: "420px" });
const fontGroups = computed(() => [
  { label: "中文艺术", fonts: ART_FONTS },
  { label: "系统中文", fonts: CHINESE_FONTS },
  { label: "英文签名", fonts: SIGNATURE_FONTS },
  { label: "本机手写", fonts: SCRIPT_FONTS },
  ...(customFonts.value.length ? [{ label: "上传的字体", fonts: customFonts.value }] : []),
]);
const currentSignFont = computed(() => signFonts.value.find((font) => font.family === signFont.value));
function fontSample(font?: ArtFont) {
  const text = signText.value.trim();
  if (font && fontCoversLatinOnly(font)) {
    const latin = text.replace(/[^\u0020-\u007E]/g, " ").replace(/\s+/g, " ").trim();
    return latin || "Signature";
  }
  return text || "签名";
}
const latinOnChinese = computed(() => !!currentSignFont.value && fontCoversLatinOnly(currentSignFont.value) && /[\u3400-\u9fff]/.test(signText.value));
function placeFontMenu() {
  const box = fontButton.value?.getBoundingClientRect();
  if (!box) return;
  const width = Math.min(440, window.innerWidth - 16);
  const left = Math.max(8, Math.min(box.left, window.innerWidth - width - 8));
  fontMenuBox.value = { top: `${box.bottom + 6}px`, left: `${left}px`, width: `${width}px` };
}
function toggleFontMenu() {
  fontMenu.value = !fontMenu.value;
  if (!fontMenu.value) return;
  placeFontMenu();
  void installArtFonts().then(() => {
    fontTick.value += 1;
    if (store.tab === "sign") void paintSignPreview();
  });
}
async function chooseFont(font: ArtFont) {
  signFont.value = font.family;
  fontMenu.value = false;
  try {
    if (font.file || font.dataUrl) {
      await installFont(font);
      await document.fonts.load(cssFont(font.family, 64));
    }
  } catch {
    app.status = `${font.label} 没能载入，画布会改用系统字`;
  }
  fontTick.value += 1;
  void paintSignPreview();
}
const signScale = computed({
  get: () => (signKind.value === "png" ? signPngScale.value : signTextScale.value),
  set: (value: number) => {
    if (signKind.value === "png") signPngScale.value = clampSignScale("png", Number(value) || 0.28);
    else signTextScale.value = clampSignScale("text", Number(value) || 0.09);
  },
});
const signCanvas = ref<HTMLCanvasElement | null>(null);
const signImageCache = new Map<string, Promise<HTMLImageElement>>();
let signPaintToken = 0;
let signDrag: { dx: number; dy: number } | null = null;
let signFrame: { x: number; y: number; w: number; h: number } | null = null;
let signBox: SignBox | null = null;

watch(
  () => ({
    kind: signKind.value,
    text: signText.value,
    font: signFont.value,
    color: signColor.value,
    stroke: signStroke.value,
    textScale: signTextScale.value,
    pngScale: signPngScale.value,
    opacity: signOpacity.value,
    x: signX.value,
    y: signY.value,
    name: signName.value,
  }),
  (draft) => localStorage.setItem("nai-sign-draft", JSON.stringify(draft)),
);

function signDraftNow() {
  return {
    kind: signKind.value,
    text: signText.value,
    font: signFont.value,
    color: signColor.value,
    stroke: signStroke.value,
  };
}

function signPlaceNow() {
  return {
    x: signX.value,
    y: signY.value,
    scale: signScale.value,
    opacity: signOpacity.value,
  };
}

function signReady() {
  if (signKind.value === "png") return !!signPng.value;
  return !!signText.value.trim();
}

function cachedSignImage(src: string) {
  let pending = signImageCache.get(src);
  if (!pending) {
    pending = loadImage(src);
    signImageCache.set(src, pending);
    if (signImageCache.size > 24) {
      const first = signImageCache.keys().next().value;
      if (first) signImageCache.delete(first);
    }
  }
  return pending;
}

watch([grainAmount, grainSize, grainColor], () => {
  const amount = Math.min(80, Math.max(1, Math.round(Number(grainAmount.value) || 18)));
  const size = Math.min(12, Math.max(1, Math.round(Number(grainSize.value) || 1)));
  if (amount !== grainAmount.value) grainAmount.value = amount;
  if (size !== grainSize.value) grainSize.value = size;
  localStorage.setItem("nai-grain-amount", String(grainAmount.value));
  localStorage.setItem("nai-grain-size", String(grainSize.value));
  localStorage.setItem("nai-grain-color", grainColor.value ? "1" : "0");
});

const selected = computed(() => store.items.find((item) => item.id === store.selectedId) || store.items[0] || null);
const stealthOn = computed(() => app.settings.stealthMode);
const shown = ref<Record<string, boolean>>({});
watch(stealthOn, (on) => {
  if (on) shown.value = {};
});
function reveal(key: string) {
  if (!stealthOn.value || shown.value[key]) return;
  shown.value = { ...shown.value, [key]: true };
}
function visible(key: string) {
  return !stealthOn.value || !!shown.value[key];
}
function queueHeld(id: string | undefined, kind: "view" | "shot") {
  if (!id || (store.tab !== "meta" && store.tab !== "sign")) return false;
  return !visible(`${store.tab}-${kind}:${id}`);
}
function carryMetaShown(before: QueueImage[], after: QueueImage[]) {
  if (!stealthOn.value) return;
  const next = { ...shown.value };
  const count = Math.min(before.length, after.length);
  for (let i = 0; i < count; i += 1) {
    for (const kind of ["shot", "view"] as const) {
      const oldKey = `meta-${kind}:${before[i].id}`;
      if (next[oldKey]) next[`meta-${kind}:${after[i].id}`] = true;
    }
  }
  shown.value = next;
}
function onQueueViewClick() {
  if ((store.tab !== "meta" && store.tab !== "sign") || !previewFile.value) return;
  reveal(`${store.tab}-view:${previewFile.value.id}`);
}
const previewFile = computed(() => {
  if (!extra.value.length) return null;
  if (isImageQueue(store.tab)) {
    return extra.value[Math.min(metaActive.value, extra.value.length - 1)] || extra.value[0];
  }
  return extra.value[0];
});

watch(
  () => ({
    tab: store.tab,
    id: previewFile.value?.id,
    src: previewFile.value ? signBaseOf(previewFile.value) : "",
    kind: signKind.value,
    text: signText.value,
    font: signFont.value,
    color: signColor.value,
    stroke: signStroke.value,
    png: signPng.value,
    x: signX.value,
    y: signY.value,
    scale: signScale.value,
    opacity: signOpacity.value,
    open: previewFile.value ? !queueHeld(previewFile.value.id, "view") : false,
  }),
  () => {
    if (store.tab !== "sign") return;
    void nextTick(() => requestAnimationFrame(() => { void paintSignPreview(); }));
  },
);

function numberedName(index: number, total: number) {
  return String(index + 1).padStart(String(Math.max(total, 1)).length, "0");
}

function fileTitle(path: string) {
  return path.split(/[/\\]/).pop() || path;
}

function byFileName<T extends { path: string }>(files: T[]) {
  return [...files].sort((a, b) => fileTitle(a.path).localeCompare(fileTitle(b.path), "zh", { numeric: true, sensitivity: "base" }));
}

function withId(file: SavedImage & { sourcePath?: string; sourceDataUrl?: string }): QueueImage {
  return {
    ...file,
    id: crypto.randomUUID(),
    sourcePath: file.sourcePath || file.path,
    sourceDataUrl: file.sourceDataUrl || file.dataUrl,
  };
}
const realPreview = computed(() => {
  const item = selected.value;
  if (!item) return "";
  return item.frames[frameIndex.value % Math.max(1, item.frames.length)] || item.dataUrl;
});

function imageSize(src: string) {
  return new Promise<{ w: number; h: number }>((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve({ w: img.naturalWidth || 800, h: img.naturalHeight || 800 });
    img.onerror = () => reject(new Error("读图失败"));
    img.src = src;
  });
}

function fitContain(src: string, width: number, height: number, pad: string) {
  return new Promise<string>((resolve, reject) => {
    const img = new Image();
    img.onload = () => {
      const canvas = document.createElement("canvas");
      canvas.width = Math.max(1, width);
      canvas.height = Math.max(1, height);
      const ctx = canvas.getContext("2d");
      if (!ctx) {
        resolve(src);
        return;
      }
      ctx.fillStyle = pad || "#ffffff";
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      const scale = Math.min(canvas.width / img.width, canvas.height / img.height);
      const nw = img.width * scale;
      const nh = img.height * scale;
      ctx.drawImage(img, (canvas.width - nw) / 2, (canvas.height - nh) / 2, nw, nh);
      resolve(canvas.toDataURL("image/png"));
    };
    img.onerror = () => reject(new Error("封面读取失败"));
    img.src = src;
  });
}

function drawDefaultCover(width: number, height: number, title: string, subtitle: string, pad: string) {
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, width);
  canvas.height = Math.max(1, height);
  const ctx = canvas.getContext("2d");
  if (!ctx) return "";
  ctx.fillStyle = pad || "#ffffff";
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  const side = Math.max(1, Math.min(canvas.width, canvas.height));
  const x = (canvas.width - side) / 2;
  const y = (canvas.height - side) / 2;
  const gradient = ctx.createLinearGradient(0, y, 0, y + side);
  gradient.addColorStop(0, "rgb(120, 80, 220)");
  gradient.addColorStop(1, "rgb(240, 120, 190)");
  ctx.fillStyle = gradient;
  ctx.fillRect(x, y, side, side);
  const size = Math.max(24, Math.round(side / 14));
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.font = `700 ${size}px "Microsoft YaHei", "Segoe UI", sans-serif`;
  const cx = canvas.width / 2;
  const cy = canvas.height / 2;
  ctx.fillStyle = "rgba(0,0,0,0.45)";
  ctx.fillText(title, cx + 2, cy - size * 0.15 + 2);
  ctx.fillStyle = "#ffffff";
  ctx.fillText(title, cx, cy - size * 0.15);
  if (subtitle.trim()) {
    ctx.font = `600 ${Math.max(18, Math.round(size * 0.66))}px "Microsoft YaHei", "Segoe UI", sans-serif`;
    ctx.fillStyle = "rgb(255, 240, 180)";
    ctx.fillText(subtitle.trim(), cx, cy + size * 0.7);
  }
  return canvas.toDataURL("image/png");
}

async function refreshCover() {
  const item = selected.value;
  if (!item) {
    coverPreview.value = "";
    return;
  }
  if (store.coverMode === "custom" && store.customCover) {
    try {
      const size = await imageSize(item.dataUrl);
      coverPreview.value = await fitContain(store.customCover, size.w, size.h, store.padColor);
    } catch {
      coverPreview.value = store.customCover;
    }
    return;
  }
  try {
    const size = await imageSize(item.dataUrl);
    coverPreview.value = drawDefaultCover(
      size.w,
      size.h,
      store.coverTitle.trim() || "点击查看原图 ~",
      store.coverSubtitle,
      store.padColor,
    );
  } catch {
    coverPreview.value = "";
  }
}

watch(selected, (item) => {
  frameIndex.value = 0;
  nameDraft.value = item?.name || "";
});

watch(
  [selected, () => store.coverMode, () => store.coverTitle, () => store.coverSubtitle, () => store.customCover, () => store.padColor],
  () => {
    void refreshCover();
  },
  { immediate: true },
);

function readFile(file: File) {
  return new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result || ""));
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(file);
  });
}

async function run<T>(fn: () => Promise<T>) {
  busy.value = true;
  try {
    return await fn();
  } catch (e) {
    app.status = e instanceof Error ? e.message : String(e);
    throw e;
  } finally {
    busy.value = false;
  }
}

async function fromPicker(target: ApngTab | "cover" | "reals" | "disguise") {
  const files = byFileName(await pickImages());
  if (!files.length) return;
  if (target === "cover") await store.setCover(files[0].dataUrl);
  if (target === "reals") {
    for (const file of files) await store.addReal(file.dataUrl, file.path.split(/[/\\]/).pop() || "真图");
    app.status = `已加入 ${files.length} 张，提示词和隐写已清掉`;
  }
  if (target === "gif") {
    for (const file of files) await store.addGif(file.dataUrl, file.path.split(/[/\\]/).pop() || "帧");
  }
  if (target === "restore") extra.value = files.map((file) => withId(file));
  if (isImageQueue(target)) {
    readyToFile.value = false;
    const incoming = await Promise.all(
      files.map(async (file) => withId({ ...file, sourcePath: file.path, dataUrl: target === "meta" ? await cleanPreview(file.dataUrl) : file.dataUrl })),
    );
    if (keepsQueue(target)) {
      extra.value = [...extra.value, ...incoming];
      metaActive.value = Math.max(extra.value.length - incoming.length, 0);
      metaPicked.value = [extra.value[metaActive.value].id];
      app.status = target === "sign"
        ? `已加入 ${incoming.length} 张，在图上拖动就能放签名`
        : `已加入 ${incoming.length} 张，队列共 ${extra.value.length} 张`;
    } else {
      metaActive.value = 0;
      metaPicked.value = [];
      extra.value = incoming;
      app.status = `已加入 ${files.length} 张，拖动缩略图可以调整顺序`;
    }
  }
}

async function fromMosaicFolder() {
  const files = byFileName(await pickImageFolder());
  if (!files.length) return;
  const incoming = files.map((file) => withId({ ...file, sourcePath: file.path }));
  extra.value = [...extra.value, ...incoming];
  metaActive.value = Math.max(extra.value.length - incoming.length, 0);
  metaPicked.value = [extra.value[metaActive.value].id];
  app.status = incoming.length >= 200
    ? `已从文件夹加入 200 张，更多的请分批放入`
    : `已从文件夹加入 ${incoming.length} 张，队列共 ${extra.value.length} 张`;
}

async function chooseMosaicDir(kind: "save" | "out") {
  const picked = await pickOutputDir();
  if (!picked) return;
  if (kind === "save") {
    mosaicSaveDir.value = picked;
    localStorage.setItem("nai-mosaic-save-dir", picked);
    app.status = `保存目录：${picked}`;
  } else {
    mosaicOutDir.value = picked;
    localStorage.setItem("nai-mosaic-out-dir", picked);
    app.status = `输出目录：${picked}`;
  }
}

function hasDiskPath(path: string) {
  return /^[a-zA-Z]:[\\/]/.test(path) || path.startsWith("\\\\") || path.startsWith("/");
}

async function fileForExport(item: QueueImage, index: number, total: number) {
  if (hasDiskPath(item.path)) return item;
  app.status = `正在准备 ${index + 1}/${total}`;
  const saved = await censorSavePng(item.dataUrl);
  return { ...item, path: saved.path, dataUrl: saved.dataUrl || item.dataUrl };
}

async function exportMosaic(items: QueueImage[]) {
  if (!items.length) return "没有可保存的图片";
  const dirs = [...new Set([mosaicSaveDir.value.trim(), mosaicOutDir.value.trim()].filter(Boolean))];
  if (!dirs.length) return "";
  const ready: QueueImage[] = [];
  for (let i = 0; i < items.length; i += 1) ready.push(await fileForExport(items[i], i, items.length));
  const byId = new Map(ready.map((item) => [item.id, item]));
  extra.value = extra.value.map((item) => byId.get(item.id) || item);
  const payload = ready.map((item, index) => ({
    path: item.path,
    sourcePath: item.sourcePath || item.path,
    name: numberedName(index, ready.length),
  }));
  const notes: string[] = [];
  for (const dir of dirs) {
    const result = await copyNumberedImages(payload, dir);
    let moved = result.moved;
    const missing = result.paths.flatMap((path, index) => (path ? [] : [index]));
    if (missing.length) {
      const retry = [];
      for (const index of missing) {
        app.status = `正在准备 ${index + 1}/${ready.length}`;
        const saved = await censorSavePng(ready[index].dataUrl);
        ready[index] = { ...ready[index], path: saved.path, dataUrl: saved.dataUrl || ready[index].dataUrl };
        retry.push({
          path: saved.path,
          sourcePath: saved.path,
          name: numberedName(index, ready.length),
        });
      }
      const again = await copyNumberedImages(retry, dir);
      moved += again.moved;
      const next = new Map(ready.map((item) => [item.id, item]));
      extra.value = extra.value.map((item) => next.get(item.id) || item);
    }
    const label = dir === mosaicSaveDir.value.trim() ? "保存目录" : "输出目录";
    const missed = moved < ready.length ? `，${ready.length - moved} 张没写上` : "";
    notes.push(`${label} ${moved} 张${missed}`);
  }
  return notes.join("，");
}

async function cleanPreview(dataUrl: string) {
  const { apngClean } = await import("@/api/tauri");
  try {
    return await apngClean(dataUrl);
  } catch {
    return dataUrl;
  }
}

async function fromFiles(files: FileList | null, target: ApngTab | "cover" | "reals" | "disguise") {
  if (!files?.length) return;
  const list = Array.from(files).sort((a, b) => a.name.localeCompare(b.name, "zh", { numeric: true, sensitivity: "base" }));
  if (target === "restore") {
    extra.value = await Promise.all(list.map(async (file) => withId({ path: file.name, dataUrl: await readFile(file) })));
    return;
  }
  if (isImageQueue(target)) {
    readyToFile.value = false;
    const incoming = await Promise.all(
      list.map(async (file) => {
        const dataUrl = await readFile(file);
        return withId({
          path: file.name,
          sourcePath: file.name,
          dataUrl: target === "meta" ? await cleanPreview(dataUrl) : dataUrl,
        });
      }),
    );
    extra.value = [...extra.value, ...incoming];
    if (keepsQueue(target)) {
      metaActive.value = Math.max(extra.value.length - incoming.length, 0);
      metaPicked.value = [extra.value[metaActive.value].id];
    }
    if (target === "meta") app.status = `已加入 ${incoming.length} 张，拖动缩略图可以调整顺序`;
    if (target === "noise") app.status = `已加入 ${incoming.length} 张，点添加杂色`;
    if (target === "sign") app.status = `已加入 ${incoming.length} 张，在图上拖动就能放签名`;
    return;
  }
  for (const file of list) {
    const dataUrl = await readFile(file);
    if (target === "cover") await store.setCover(dataUrl);
    if (target === "reals") await store.addReal(dataUrl, file.name);
    if (target === "gif") await store.addGif(dataUrl, file.name);
  }
  if (target === "reals") app.status = `已加入 ${list.length} 张，提示词和隐写已清掉`;
}

async function onPaste(ev: ClipboardEvent) {
  const files = Array.from(ev.clipboardData?.files || []).filter((file) => file.type.startsWith("image/"));
  if (!files.length) return;
  ev.preventDefault();
  if (store.tab === "disguise") await fromFiles(asFileList(files), "reals");
  else if (store.tab === "webp") await addWebpReals(files);
  else if (store.tab === "gif") await fromFiles(asFileList(files), "gif");
  else if (store.tab === "restore") await fromFiles(asFileList(files), "restore");
  else if (store.tab === "meta") await fromFiles(asFileList(files), "meta");
  else if (store.tab === "mosaic") await fromFiles(asFileList(files), "mosaic");
  else if (store.tab === "noise") await fromFiles(asFileList(files), "noise");
  else if (store.tab === "sign") await fromFiles(asFileList(files), "sign");
}

function asFileList(files: File[]) {
  const transfer = new DataTransfer();
  files.forEach((file) => transfer.items.add(file));
  return transfer.files;
}

async function coverSource(item: ApngItem) {
  if (store.coverMode === "custom" && store.customCover) return store.customCover;
  if (coverPreview.value && selected.value?.id === item.id) return coverPreview.value;
  const size = await imageSize(item.dataUrl);
  return drawDefaultCover(size.w, size.h, store.coverTitle.trim() || "点击查看原图 ~", store.coverSubtitle, store.padColor);
}

async function disguiseOne(item: ApngItem) {
  const cover = await coverSource(item);
  if (!cover) throw new Error("封面还没准备好");
  const serial = antiSwallow.value ? rollSerial() : "";
  const saved = await apngDisguise({
    cover,
    reals: item.frames,
    delayMs: item.frames.length > 1 ? item.delayMs : 100,
    padColor: store.padColor,
    name: item.name.endsWith(".png") ? item.name : `${item.name}.png`,
    serial: serial || undefined,
  });
  store.patchItem(item.id, { status: "done", outPath: saved.path, outUrl: saved.dataUrl, error: "" });
  return { ...saved, serial };
}

async function disguiseCurrent(copy = false) {
  const item = selected.value;
  if (!item) {
    app.status = "先把真图放进队列";
    return;
  }
  const saved = await run(() => disguiseOne(item));
  const tag = saved.serial ? `防吞序号 ${saved.serial}。` : "";
  if (copy) {
    await copyImageFiles([saved.path]);
    app.status = `已伪装并复制 APNG 文件，${tag}到聊天窗口 Ctrl+V 粘贴`;
    return;
  }
  app.status = `已伪装：缩略图是封面，点开才是真图。${tag}${saved.path}`;
}

async function disguiseAll() {
  if (!store.items.length) return;
  let ok = 0;
  await run(async () => {
    for (const item of store.items) {
      try {
        await disguiseOne(item);
        ok += 1;
      } catch (e) {
        store.patchItem(item.id, { status: "error", error: e instanceof Error ? e.message : String(e) });
      }
    }
  });
  app.status = `全部伪装完成 ${ok}/${store.items.length}`;
}

async function copyCurrent() {
  const item = selected.value;
  if (!item) {
    app.status = "先把真图放进队列";
    return;
  }
  if (antiSwallow.value || item.status !== "done" || !item.outPath) {
    await disguiseCurrent(true);
    return;
  }
  await run(() => copyImageFiles([item.outPath]));
  app.status = "已复制 APNG 文件，到聊天窗口 Ctrl+V 粘贴";
}

function onCopyApng(ev: Event) {
  ev.preventDefault();
  void copyCurrent();
}

function onCopyShortcut(ev: ClipboardEvent) {
  const target = ev.target as HTMLElement | null;
  if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable)) {
    return;
  }
  if (store.tab !== "disguise" && store.tab !== "webp") return;
  if (store.tab === "webp") {
    ev.preventDefault();
    void copyWebpComposite();
    return;
  }
  if (!selected.value) return;
  ev.preventDefault();
  void copyCurrent();
}

function applyName() {
  const item = selected.value;
  const name = nameDraft.value.trim();
  if (!item || !name) return;
  store.patchItem(item.id, { name, status: "pending", outPath: "", outUrl: "" });
}

const gifOutPath = ref("");

watch(
  () => [store.gifFrames.map((item) => item.id).join("|"), store.delayMs, store.padColor, store.fitFirst] as const,
  () => {
    gifOutPath.value = "";
  },
);

async function exportGif() {
  const serial = antiSwallow.value ? rollSerial() : "";
  const saved = await apngGif({
    frames: store.gifFrames.map((item) => item.dataUrl),
    delayMs: store.delayMs,
    padColor: store.padColor,
    fitFirst: store.fitFirst,
    serial: serial || undefined,
  });
  extra.value = [withId(saved)];
  gifOutPath.value = saved.path;
  return { ...saved, serial };
}

async function makeGif() {
  const saved = await run(() => exportGif());
  const tag = saved.serial ? `防吞序号 ${saved.serial}。` : "";
  app.status = `已合成 GIF。${tag}${saved.path}`;
}

async function copyGif() {
  if (store.gifFrames.length < 2) {
    app.status = "至少 2 帧才能复制 GIF";
    return;
  }
  const saved = antiSwallow.value || !gifOutPath.value ? await run(() => exportGif()) : { path: gifOutPath.value, serial: "" };
  await run(() => copyImageFiles([saved.path]));
  const tag = saved.serial ? `防吞序号 ${saved.serial}。` : "";
  app.status = `已复制 GIF 文件，${tag}到聊天窗口 Ctrl+V 粘贴`;
}

async function sendGifToDisguise() {
  if (store.gifFrames.length < 2) {
    app.status = "至少 2 帧才能加入伪装";
    return;
  }
  const ok = await store.addAnimation(store.gifFrames.map((item) => item.dataUrl), "循环动画", store.delayMs);
  app.status = ok ? `已把 ${store.gifFrames.length} 帧放进伪装队列` : "伪装队列已满";
}

function sendQueueToGif() {
  const frames = store.items.flatMap((item) => item.frames);
  if (!frames.length) return;
  frames.forEach((url, i) => {
    store.gifFrames.push({ id: crypto.randomUUID(), name: `帧${i + 1}`, dataUrl: url });
  });
  store.tab = "gif";
  app.status = `已把队列里的 ${frames.length} 帧放进 GIF`;
}

function focusExtra(index: number) {
  if (index <= 0 || index >= extra.value.length) return;
  const next = [...extra.value];
  const [item] = next.splice(index, 1);
  extra.value = [item, ...next];
}

function moveMetaGroup(ids: string[], dropIndex: number) {
  const chosen = new Set(ids);
  const block = extra.value.filter((item) => chosen.has(item.id));
  if (!block.length) return;
  const rest = extra.value.filter((item) => !chosen.has(item.id));
  let insertAt = 0;
  const end = Math.min(Math.max(dropIndex, 0), extra.value.length);
  for (let i = 0; i < end; i += 1) {
    if (!chosen.has(extra.value[i].id)) insertAt += 1;
  }
  rest.splice(insertAt, 0, ...block);
  const activeId = extra.value[metaActive.value]?.id;
  extra.value = rest;
  const nextActive = rest.findIndex((item) => item.id === activeId);
  if (nextActive >= 0) metaActive.value = nextActive;
}

function metaIndexAt(clientX: number) {
  const queue = metaQueue.value;
  if (!queue) return dragFrom.value;
  const shots = [...queue.querySelectorAll<HTMLElement>(".shot")];
  if (!shots.length) return dragFrom.value;
  for (let i = 0; i < shots.length; i += 1) {
    const box = shots[i].getBoundingClientRect();
    const mid = box.left + box.width / 2;
    if (clientX < mid) return i;
  }
  return shots.length;
}

function queueCanSort() {
  return isImageQueue(store.tab);
}

function onMetaPointerDown(index: number, ev: PointerEvent) {
  if (!queueCanSort() || ev.button !== 0) return;
  const item = extra.value[index];
  if (!item) return;
  if (store.tab === "meta" || store.tab === "sign") reveal(`${store.tab}-shot:${item.id}`);
  metaDownCtrl = ev.ctrlKey || ev.metaKey;
  metaDownShift = ev.shiftKey;
  metaWasPicked = metaPicked.value.includes(item.id);
  if (metaDownShift) {
    const start = Math.min(metaAnchor, index);
    const end = Math.max(metaAnchor, index);
    metaPicked.value = extra.value.slice(start, end + 1).map((file) => file.id);
  } else if (metaDownCtrl) {
    if (!metaWasPicked) metaPicked.value = [...metaPicked.value, item.id];
  } else if (!metaWasPicked) {
    metaPicked.value = [item.id];
  }
  if (!metaDownShift) metaAnchor = index;
  metaActive.value = index;
  dragFrom.value = index;
  dragOver.value = index;
  metaPointer = ev.pointerId;
  metaStartX = ev.clientX;
  metaStartY = ev.clientY;
  metaMoved = false;
  (ev.currentTarget as HTMLElement).setPointerCapture(ev.pointerId);
}

function onMetaPointerMove(ev: PointerEvent) {
  if (metaPointer < 0 || ev.pointerId !== metaPointer || dragFrom.value < 0) return;
  if (!metaMoved && Math.hypot(ev.clientX - metaStartX, ev.clientY - metaStartY) < 6) return;
  metaMoved = true;
  metaSorting.value = true;
  const queue = metaQueue.value;
  if (queue) {
    const box = queue.getBoundingClientRect();
    if (ev.clientX < box.left + 48) queue.scrollLeft -= 18;
    if (ev.clientX > box.right - 48) queue.scrollLeft += 18;
  }
  dragOver.value = metaIndexAt(ev.clientX);
}

function onMetaPointerUp(ev: PointerEvent) {
  if (metaPointer < 0 || ev.pointerId !== metaPointer) return;
  const from = dragFrom.value;
  const index = dragOver.value;
  const item = extra.value[from];
  if (metaMoved && item) {
    const ids = metaPicked.value.includes(item.id) ? [...metaPicked.value] : [item.id];
    moveMetaGroup(ids, index);
  } else if (item) {
    if (metaDownCtrl && metaWasPicked) metaPicked.value = metaPicked.value.filter((id) => id !== item.id);
    else if (!metaDownCtrl && !metaDownShift) metaPicked.value = [item.id];
    metaActive.value = from;
  }
  dragFrom.value = -1;
  dragOver.value = -1;
  metaPointer = -1;
  metaSorting.value = false;
  metaMoved = false;
}

function webpName(raw: string) {
  const name = raw.split(/[/\\]/).pop()?.replace(/\.[^.]+$/, "").trim();
  return name || "真图";
}

async function setWebpCover(dataUrl: string, name: string) {
  const cover = { name: webpName(name), dataUrl: await cleanPreview(dataUrl) };
  store.webpCover = cover;
  await writeWebpCover(cover);
  app.status = "封面已记住，离开页面也不会丢";
}

function clearWebpCover() {
  store.webpCover = null;
  void writeWebpCover(null);
}

async function addWebpCover(file: File) {
  await setWebpCover(await readFile(file), file.name);
}

function onWebpCoverFile(ev: Event) {
  const input = ev.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (file) void addWebpCover(file);
}

function onWebpRealFiles(ev: Event) {
  const input = ev.target as HTMLInputElement;
  const files = [...(input.files || [])];
  input.value = "";
  void addWebpReals(files);
}

function onWebpCoverDrop(ev: DragEvent) {
  const file = ev.dataTransfer?.files?.[0];
  if (file) void addWebpCover(file);
}

async function copyWebpComposite(item: ApngItem | null = selected.value) {
  const cover = store.webpCover?.dataUrl;
  if (!cover) {
    app.status = "先选一张封面";
    return;
  }
  if (!item) {
    app.status = "先把真图放进队列";
    return;
  }
  app.status = "正在合成 WebP…";
  try {
    const saved = await run(() =>
      apngCoverWebp({
        cover,
        real: item.frames[0] || item.dataUrl,
        delayMs: Math.min(600000, Math.max(20, Math.round(webpDelay.value) || 60000)),
        quality: Math.min(100, Math.max(1, Math.round(webpQuality.value) || 100)),
        padColor: store.padColor,
        name: item.name,
      }),
    );
    await copyImageFiles([saved.path]);
    app.status = "已复制合成 WebP，缩略图是封面，点开才是真图。到聊天窗口 Ctrl+V 粘贴";
  } catch (error) {
    app.status = error instanceof Error ? error.message : String(error || "合成或复制失败");
  }
}

let webpMenuOpenedAt = 0;

function openWebpMenu(ev: MouseEvent, item?: ApngItem) {
  ev.preventDefault();
  webpMenuOpenedAt = Date.now();
  if (item) store.selectedId = item.id;
  webpMenu.value = {
    x: Math.max(8, Math.min(ev.clientX, window.innerWidth - 168)),
    y: Math.max(8, Math.min(ev.clientY, window.innerHeight - 56)),
    item: item || selected.value,
  };
}

function closeWebpMenu() {
  webpMenu.value = null;
}

function copyFromWebpMenu() {
  const item = webpMenu.value?.item ?? selected.value;
  webpMenu.value = null;
  void copyWebpComposite(item);
}

function onWebpMenuAway(ev: Event) {
  if (Date.now() - webpMenuOpenedAt < 300) return;
  const target = ev.target as HTMLElement | null;
  if (!target?.closest(".font-pick")) fontMenu.value = false;
  if (target?.closest(".webp-ctx")) return;
  webpMenu.value = null;
}

function onWebpMenuKey(ev: KeyboardEvent) {
  if (ev.key === "Escape") {
    webpMenu.value = null;
    fontMenu.value = false;
  }
}

function onWebpDrop(ev: DragEvent) {
  void addWebpReals([...(ev.dataTransfer?.files || [])]);
}

async function addWebpFromFolder() {
  const files = byFileName(await pickImageFolder());
  if (!files.length) return;
  let added = 0;
  for (const file of files) {
    if (await store.addReal(file.dataUrl, webpName(file.path), { keepTab: true })) added += 1;
  }
  store.tab = "webp";
  app.status = added ? `真图 ${store.items.length} 张，伪装队列里也有` : "没有加进去，队列可能已满";
}

async function addWebpReals(files: File[]) {
  let added = 0;
  for (const file of files) {
    if (!file.type.startsWith("image/") && !/\.(png|jpe?g|webp|gif|bmp)$/i.test(file.name)) continue;
    if (await store.addReal(await readFile(file), file.name, { keepTab: true })) added += 1;
  }
  store.tab = "webp";
  if (added) app.status = `真图 ${store.items.length} 张，伪装队列里也有`;
}

async function chooseWebpDir() {
  const picked = await pickOutputDir();
  if (!picked) return "";
  webpDir.value = picked;
  localStorage.setItem("nai-webp-out-dir", picked);
  return picked;
}

async function runWebpBatch() {
  const cover = store.webpCover?.dataUrl;
  if (!cover) {
    app.status = "先选一张封面";
    return;
  }
  if (!store.items.length) {
    app.status = "先加入真图";
    return;
  }
  const dir = webpDir.value || (await chooseWebpDir());
  if (!dir) {
    app.status = "先选择输出目录";
    return;
  }
  webpCancel.value = false;
  busy.value = true;
  const lines: string[] = [];
  let ok = 0;
  let failed = 0;
  const started = Date.now();
  let last: SavedImage | null = null;
  try {
    for (const real of store.items) {
      if (webpCancel.value) break;
      const stamp = new Date().toLocaleTimeString("zh-CN", { hour12: false });
      try {
        const saved = await apngCoverWebp({
          cover,
          real: real.dataUrl,
          delayMs: Math.min(600000, Math.max(20, Math.round(webpDelay.value) || 60000)),
          quality: Math.min(100, Math.max(1, Math.round(webpQuality.value) || 100)),
          padColor: store.padColor,
          name: real.name,
          outDir: dir,
        });
        ok += 1;
        last = saved;
        lines.push(`${stamp}  ✓  ${real.name}.webp`);
      } catch (error) {
        failed += 1;
        lines.push(`${stamp}  ✕  ${real.name}  ${error instanceof Error ? error.message : String(error)}`);
      }
      webpLog.value = lines.join("\n");
    }
    const seconds = ((Date.now() - started) / 1000).toFixed(1);
    const stamp = new Date().toLocaleTimeString("zh-CN", { hour12: false });
    lines.push(`${stamp}  结果：成功 ${ok} 张，失败 ${failed} 张，用时 ${seconds} 秒。输出目录：${dir}`);
    if (last) {
      try {
        const restored = await apngRestore(last.dataUrl);
        lines.push(`${stamp}  还原真图：拆出 ${restored.length} 张，第一张在 ${restored[0]?.path || "未知位置"}`);
        app.status = `双帧 WebP 完成 ${ok} 张。还原真图已拆出封面后面的真图。`;
      } catch (error) {
        lines.push(`${stamp}  还原真图失败：${error instanceof Error ? error.message : String(error)}`);
        app.status = `双帧 WebP 完成 ${ok} 张，但这张没能还原出真图`;
      }
    } else {
      app.status = failed ? "双帧 WebP 没有成功的文件" : "已停止";
    }
    webpLog.value = lines.join("\n");
  } finally {
    busy.value = false;
  }
}

async function applyPending() {
  const batch = store.takePending();
  if (!batch.length) return;
  if (store.tab === "webp") {
    for (const file of batch) await store.addReal(file.dataUrl, webpName(file.path), { keepTab: true });
    store.tab = "webp";
    app.status = `真图 ${store.items.length} 张，伪装队列里也有`;
    return;
  }
  if (store.tab === "restore") {
    extra.value = batch.map((file) => withId(file));
    return;
  }
  if (isImageQueue(store.tab)) {
    readyToFile.value = false;
    metaActive.value = 0;
    metaPicked.value = [];
    extra.value = await Promise.all(
      batch.map(async (file) => withId({ ...file, sourcePath: file.path, dataUrl: await cleanPreview(file.dataUrl) })),
    );
  }
}

watch(() => store.pendingTick, () => {
  void applyPending();
}, { immediate: true });

async function restore() {
  if (!extra.value.length) {
    app.status = "先选一张伪装图，要原文件，不能是截图";
    return;
  }
  const outs: SavedImage[] = [];
  await run(async () => {
    for (const src of extra.value) outs.push(...(await apngRestore(src.dataUrl)));
  });
  extra.value = outs.map((file) => withId(file));
  app.status = outs[0] ? `已还原 ${outs.length} 张，第一张在 ${outs[0].path}` : "没有拆出隐藏帧";
}

async function strip() {
  if (!extra.value.length) return;
  const before = extra.value.slice();
  const outs: QueueImage[] = [];
  await run(async () => {
    for (const [index, src] of before.entries()) {
      const saved = await apngStrip(src.dataUrl, numberedName(index, before.length));
      outs.push(withId({ ...saved, sourcePath: src.sourcePath || src.path }));
    }
  });
  extra.value = outs;
  carryMetaShown(before, outs);
  readyToFile.value = outs.length > 0;
  const last = numberedName(Math.max(outs.length - 1, 0), outs.length);
  app.status = outs.length > 1
    ? `已清除 ${outs.length} 张，按当前顺序命名为 ${numberedName(0, outs.length)}.png 到 ${last}.png`
    : `已清除元数据：${outs[0]?.path || ""}`;
}

async function chooseGrainDir() {
  const picked = await pickOutputDir();
  if (!picked) return "";
  grainSaveDir.value = picked;
  localStorage.setItem("nai-grain-save-dir", picked);
  app.status = `杂色保存位置：${picked}`;
  return picked;
}

async function addGrain() {
  if (!extra.value.length) return;
  const amount = Math.min(80, Math.max(1, Math.round(Number(grainAmount.value) || 18)));
  const size = Math.min(12, Math.max(1, Math.round(Number(grainSize.value) || 1)));
  grainAmount.value = amount;
  grainSize.value = size;
  const outs: QueueImage[] = [];
  await run(async () => {
    for (const [index, src] of extra.value.entries()) {
      app.status = `正在加杂色 ${index + 1}/${extra.value.length}`;
      const saved = await apngGrain({
        image: src.sourceDataUrl || src.dataUrl,
        amount,
        size,
        color: grainColor.value,
        name: numberedName(index, extra.value.length),
      });
      outs.push(withId({
        ...saved,
        sourcePath: src.sourcePath || src.path,
        sourceDataUrl: src.sourceDataUrl || src.dataUrl,
        grained: true,
      }));
    }
  });
  extra.value = outs;
  metaActive.value = Math.min(metaActive.value, Math.max(outs.length - 1, 0));
  const kind = grainColor.value ? "彩色杂色" : "单色噪点";
  app.status = `已给 ${outs.length} 张加上${kind}，强度 ${amount}，颗粒 ${size} 像素。再点一次会按原图重加。`;
}

function pictureForNext(item: QueueImage) {
  if (item.grained && item.dataUrl) return item.dataUrl;
  return item.sourceDataUrl || item.dataUrl;
}

function sendGrainedTo(target: "meta" | "mosaic") {
  const ready = extra.value.filter((item) => item.grained && item.dataUrl);
  if (!ready.length) {
    app.status = "先给图片添加杂色";
    return;
  }
  const readyIds = new Set(ready.map((item) => item.id));
  const index = extra.value.findIndex((item) => readyIds.has(item.id));
  metaActive.value = index >= 0 ? index : 0;
  const current = extra.value[metaActive.value];
  metaPicked.value = current ? [current.id] : [];
  if (target === "meta") readyToFile.value = false;
  store.tab = target;
  const label = target === "meta" ? "清除元数据" : "打码";
  const skipped = extra.value.length - ready.length;
  app.status = skipped
    ? `已把 ${ready.length} 张杂色图放进${label}，还有 ${skipped} 张没加杂色`
    : `已把 ${ready.length} 张杂色图放进${label}`;
}

async function saveGrain() {
  const queued = extra.value.filter((item) => item.grained && item.path);
  if (!queued.length) {
    app.status = "先给图片添加杂色";
    return;
  }
  const dest = grainSaveDir.value || (await chooseGrainDir());
  if (!dest) {
    app.status = "先选择保存位置";
    return;
  }
  await run(async () => {
    const result = await copyNumberedImages(
      queued.map((item, index) => ({
        path: item.path,
        sourcePath: item.sourcePath || item.path,
        name: numberedName(index, queued.length),
      })),
      dest,
    );
    const last = numberedName(Math.max(queued.length - 1, 0), queued.length);
    app.status = result.moved
      ? `已把 ${result.moved} 张杂色图保存到 ${dest}，从 ${numberedName(0, queued.length)}.png 到 ${last}.png`
      : "这些图片已经在所选位置";
  });
}

function signBaseOf(item: QueueImage) {
  return item.sourceDataUrl || item.dataUrl;
}

async function bootSigns() {
  try {
    await installBundledFonts();
    void installArtFonts().then(() => {
      fontTick.value += 1;
      if (store.tab === "sign") void paintSignPreview();
    });
    const [library, fonts] = await Promise.all([loadSignLibrary(), loadCustomFonts()]);
    signLibrary.value = library;
    const ready: ArtFont[] = [];
    for (const font of fonts) {
      try {
        await installFont(font);
        ready.push(font);
      } catch {
        /* 打不开的字体不再留在库里 */
      }
    }
    customFonts.value = ready;
    if (ready.length !== fonts.length) await writeCustomFonts(ready);
    if (!signFonts.value.some((item) => item.family === signFont.value)) signFont.value = BUILTIN_FONTS[0].family;
  } catch {
    /* 签名库打不开时，这次仍可以现写 */
  }
  if (store.tab === "sign") void paintSignPreview();
}

async function paintSignPreview() {
  const token = ++signPaintToken;
  const canvas = signCanvas.value;
  const file = previewFile.value;
  if (!canvas || store.tab !== "sign" || !file) return;
  const view = canvas.parentElement;
  if (!view) return;
  const src = signBaseOf(file);
  const img = await cachedSignImage(src);
  if (token !== signPaintToken || store.tab !== "sign") return;
  const current = previewFile.value;
  if (!current || signBaseOf(current) !== src) return;
  const cssW = Math.max(1, view.clientWidth - 16);
  const cssH = Math.max(1, view.clientHeight - 16);
  if (cssW < 8 || cssH < 8) return;
  const dpr = Math.min(2, window.devicePixelRatio || 1);
  canvas.width = Math.floor(cssW * dpr);
  canvas.height = Math.floor(cssH * dpr);
  canvas.style.width = `${cssW}px`;
  canvas.style.height = `${cssH}px`;
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, cssW, cssH);
  const fit = Math.min(cssW / img.width, cssH / img.height);
  const dw = img.width * fit;
  const dh = img.height * fit;
  const ox = (cssW - dw) / 2;
  const oy = (cssH - dh) / 2;
  signFrame = { x: ox, y: oy, w: dw, h: dh };
  ctx.drawImage(img, ox, oy, dw, dh);
  const draft = signDraftNow();
  const mark = draft.kind === "png" && signPng.value ? await cachedSignImage(signPng.value) : null;
  if (token !== signPaintToken) return;
  const box = drawSignature(ctx, signFrame, mark, draft, signPlaceNow());
  signBox = box;
  if (!box) return;
  ctx.save();
  ctx.strokeStyle = "rgba(245,243,194,0.9)";
  ctx.setLineDash([5, 4]);
  ctx.lineWidth = 1;
  ctx.strokeRect(box.x - 6, box.y - 6, box.w + 12, box.h + 12);
  ctx.restore();
}

function signPoint(ev: PointerEvent) {
  const canvas = signCanvas.value;
  if (!canvas) return null;
  const rect = canvas.getBoundingClientRect();
  return { x: ev.clientX - rect.left, y: ev.clientY - rect.top };
}

function moveSignTo(px: number, py: number) {
  if (!signFrame?.w || !signFrame.h) return;
  signX.value = Math.min(1, Math.max(0, (px - signFrame.x) / signFrame.w));
  signY.value = Math.min(1, Math.max(0, (py - signFrame.y) / signFrame.h));
}

function onSignDown(ev: PointerEvent) {
  if (!signFrame) return;
  const point = signPoint(ev);
  if (!point) return;
  const box = signBox;
  const hit = !!box && point.x >= box.x - 8 && point.x <= box.x + box.w + 8 && point.y >= box.y - 8 && point.y <= box.y + box.h + 8;
  if (hit && box) signDrag = { dx: point.x - (box.x + box.w / 2), dy: point.y - (box.y + box.h / 2) };
  else {
    signDrag = { dx: 0, dy: 0 };
    moveSignTo(point.x, point.y);
  }
  (ev.currentTarget as HTMLElement).setPointerCapture?.(ev.pointerId);
}

function onSignMove(ev: PointerEvent) {
  if (!signDrag) return;
  const point = signPoint(ev);
  if (!point) return;
  moveSignTo(point.x - signDrag.dx, point.y - signDrag.dy);
}

function onSignUp() {
  signDrag = null;
}

function pickSignKind(kind: "png" | "text") {
  signKind.value = kind;
}

async function onSignPng(ev: Event) {
  const input = ev.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file) return;
  try {
    signPng.value = await shrinkDataUrl(await readFile(file), 800);
    signPngName.value = file.name.replace(/\.[^.]+$/, "") || "图片签名";
    signKind.value = "png";
    if (!signName.value.trim()) signName.value = signPngName.value;
    signEditingId.value = "";
  } catch (error) {
    app.status = error instanceof Error ? error.message : "这张签名图读不出来";
  }
}

async function onSignFontFile(ev: Event) {
  const input = ev.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file) return;
  if (file.size > 4 * 1024 * 1024) {
    app.status = "字体文件超过 4MB，换一个小一点的";
    return;
  }
  if (customFonts.value.length >= 8) {
    app.status = "自己的字体最多留 8 个，先删掉不用的";
    return;
  }
  try {
    const id = crypto.randomUUID();
    const family = `nai-sign-${id}`;
    const dataUrl = await readFile(file);
    const font = { id, label: file.name.replace(/\.[^.]+$/, "") || "自己的字体", family, dataUrl };
    await installFont(font);
    customFonts.value = [...customFonts.value, font];
    signFont.value = family;
    signKind.value = "text";
    await writeCustomFonts(customFonts.value);
    app.status = `已加上字体 ${font.label}`;
  } catch (error) {
    app.status = error instanceof Error ? error.message : "这个字体打不开";
  }
}

async function saveSignToLibrary() {
  if (!signReady()) {
    app.status = signKind.value === "png" ? "先选一张 PNG 签名" : "先写上要签的字";
    return;
  }
  const image = signKind.value === "png" ? await shrinkDataUrl(signPng.value, 640) : "";
  const name = signName.value.trim() || (signKind.value === "text" ? signText.value.trim() : signPngName.value) || "签名";
  const record: SignRecord = {
    id: signEditingId.value || crypto.randomUUID(),
    name,
    kind: signKind.value,
    image,
    text: signText.value.trim(),
    font: signFont.value,
    color: signColor.value,
    stroke: signStroke.value,
    createdAt: signLibrary.value.find((item) => item.id === signEditingId.value)?.createdAt || Date.now(),
  };
  const rest = signLibrary.value.filter((item) => item.id !== record.id);
  signLibrary.value = [record, ...rest].slice(0, 30);
  signEditingId.value = record.id;
  signName.value = name;
  try {
    await writeSignLibrary(signLibrary.value);
    app.status = `已存入签名库：${name}`;
  } catch {
    app.status = `「${name}」先留在这次打开里，没能写进本机`;
  }
}

function forkSign() {
  signEditingId.value = "";
  app.status = "下一次存入会变成一条新签名";
}

async function removeCurrentFont() {
  const font = customFonts.value.find((item) => item.family === signFont.value);
  if (!font) return;
  if (signLibrary.value.some((item) => item.font === font.family)) {
    app.status = "签名库里还有条目用这款字体，先去掉那些签名";
    return;
  }
  customFonts.value = customFonts.value.filter((item) => item.family !== font.family);
  signFont.value = BUILTIN_FONTS[0].family;
  try {
    await writeCustomFonts(customFonts.value);
  } catch {
    app.status = "这款字体已从列表拿掉，但本机记录没能更新";
    return;
  }
  app.status = `已去掉字体 ${font.label}`;
}

async function useSign(item: SignRecord) {
  signEditingId.value = item.id;
  signKind.value = item.kind;
  signText.value = item.text;
  signFont.value = item.font || BUILTIN_FONTS[0].family;
  signColor.value = item.color || "#ffffff";
  signStroke.value = item.stroke;
  signName.value = item.name;
  signPng.value = item.image || "";
  signPngName.value = item.kind === "png" ? item.name : "";
  const font = customFonts.value.find((entry) => entry.family === item.font);
  if (font) {
    try {
      await installFont(font);
    } catch {
      app.status = `字体 ${font.label} 打不开，已改用楷体`;
      signFont.value = BUILTIN_FONTS[0].family;
    }
  }
  try {
    await document.fonts.load(cssFont(signFont.value, 48));
  } catch {
    /* 系统里没有这款字时，画布会用后面的楷体 */
  }
  void paintSignPreview();
}

async function removeSign(id: string) {
  const item = signLibrary.value.find((entry) => entry.id === id);
  signLibrary.value = signLibrary.value.filter((entry) => entry.id !== id);
  if (signEditingId.value === id) signEditingId.value = "";
  try {
    await writeSignLibrary(signLibrary.value);
  } catch {
    app.status = "这条已从列表拿掉，但本机记录没能更新";
    return;
  }
  app.status = item ? `已从签名库去掉 ${item.name}` : "已从签名库去掉";
}

async function chooseSignDir() {
  const picked = await pickOutputDir();
  if (!picked) return "";
  signSaveDir.value = picked;
  localStorage.setItem("nai-sign-save-dir", picked);
  app.status = `签名保存位置：${picked}`;
  return picked;
}

async function applySign(all: boolean) {
  if (!extra.value.length) return;
  if (!signReady()) {
    app.status = signKind.value === "png" ? "先选一张 PNG 签名" : "先写上要签的字";
    return;
  }
  const indexes = all
    ? extra.value.map((_, index) => index)
    : [Math.min(metaActive.value, extra.value.length - 1)];
  const draft = signDraftNow();
  if (draft.kind === "text") {
    const bundled = [...ART_FONTS, ...SIGNATURE_FONTS].find((font) => font.family === draft.font);
    if (bundled) {
      try {
        await installFont(bundled);
      } catch {
        /* 下面的 load 失败时画布会退回手写体 */
      }
    }
    try {
      await document.fonts.load(cssFont(draft.font, 64));
    } catch {
      /* 系统里没有这款字时，画布会用后面的手写体 */
    }
  }
  const place = signPlaceNow();
  const mark = draft.kind === "png" ? await cachedSignImage(signPng.value) : null;
  const next = extra.value.slice();
  await run(async () => {
    for (const index of indexes) {
      const src = next[index];
      app.status = `正在签名 ${index + 1}/${extra.value.length}`;
      const base = signBaseOf(src);
      const dataUrl = await renderSigned(base, mark, draft, place);
      let saved: SavedImage;
      try {
        saved = await censorSavePng(dataUrl);
      } catch {
        saved = { path: "", dataUrl };
      }
      const baked = withId({
        path: saved.path,
        dataUrl: saved.dataUrl,
        sourcePath: src.sourcePath || src.path,
        sourceDataUrl: base,
      });
      next[index] = { ...baked, id: src.id, censored: src.censored, block: src.block, grained: src.grained, signed: true };
    }
  });
  extra.value = next;
  const where = all ? "同一位置" : "当前这张";
  const unwritten = indexes.filter((index) => !next[index]?.path).length;
  app.status = unwritten
    ? `签名已经画上，但有 ${unwritten} 张没写成文件`
    : `已给 ${indexes.length} 张按${where}加上签名。再点一次会按原图重签。`;
}

async function saveSigned() {
  const queued = extra.value.filter((item) => item.signed && item.path);
  const memory = extra.value.some((item) => item.signed && !item.path);
  if (!queued.length) {
    app.status = memory ? "签名已经画上，但还没写成文件。请在桌面版里再点一次签名。" : "先给图片加上签名";
    return;
  }
  const dest = signSaveDir.value || (await chooseSignDir());
  if (!dest) {
    app.status = "先选择保存位置";
    return;
  }
  await run(async () => {
    const result = await copyNumberedImages(
      queued.map((item, index) => ({
        path: item.path,
        sourcePath: item.sourcePath || item.path,
        name: numberedName(index, queued.length),
      })),
      dest,
    );
    const last = numberedName(Math.max(queued.length - 1, 0), queued.length);
    app.status = result.moved
      ? `已把 ${result.moved} 张签名图保存到 ${dest}，从 ${numberedName(0, queued.length)}.png 到 ${last}.png`
      : "这些图片已经在所选位置";
  });
}

async function chooseSaveDir() {
  const picked = await pickOutputDir();
  if (!picked) return "";
  saveDir.value = picked;
  localStorage.setItem("nai-clean-save-dir", picked);
  app.status = `保存位置：${picked}`;
  return picked;
}

async function saveToFolders() {
  const queued = extra.value.filter((item) => item.path && item.sourcePath);
  if (!queued.length) {
    app.status = "没有可保存的图片";
    return;
  }
  const dest = saveDir.value || (await chooseSaveDir());
  if (!dest) {
    app.status = "先选择保存位置";
    return;
  }
  await run(async () => {
    const result = await fileCleanedImages(
      queued.map((item, index) => ({
        path: item.path,
        sourcePath: item.sourcePath || item.path,
        name: numberedName(index, queued.length),
      })),
      dest,
    );
    const next = [...extra.value];
    let cursor = 0;
    for (let i = 0; i < next.length; i += 1) {
      if (!next[i].path || !next[i].sourcePath) continue;
      next[i] = { ...next[i], path: result.paths[cursor] || next[i].path };
      cursor += 1;
    }
    extra.value = next;
    const last = numberedName(Math.max(queued.length - 1, 0), queued.length);
    app.status = result.moved
      ? `已把 ${result.moved} 张按顺序保存到 ${dest}，从 ${numberedName(0, queued.length)}.png 到 ${last}.png`
      : "这些图片已经在所选位置";
    if (result.skipped) app.status += `，${result.skipped} 张没保存`;
  });
}

async function mosaic() {
  if (!extra.value.length) return;
  reviewSaveToken += 1;
  reviewDirty = false;
  const chosen = censorEngines.value.filter((engine) => engine.kind !== "face" && enginePref.value[engine.id]?.on);
  if (!chosen.length) {
    app.status = "先勾选至少一个检测模型";
    return;
  }
  const missing = chosen.filter((engine) => !engine.present);
  if (missing.length) {
    app.status = `还没准备好：${missing.map((engine) => engine.title).join("、")}。到设置 → 打码模型里下载。`;
    return;
  }
  if (censorFace.value && !faceReady.value) {
    app.status = "面部保护需要先下载面部检测模型";
    return;
  }
  const outs: QueueImage[] = [];
  let hits = 0;
  let untouched = 0;
  let block = 0;
  let note = "";
  await run(async () => {
    for (const src of extra.value) {
      app.status = `正在打码 ${outs.length + 1}/${extra.value.length}`;
      const out = await censorApply({
        image: pictureForNext(src),
        engines: chosen.map((engine) => ({ id: engine.id, conf: enginePref.value[engine.id]?.conf || 0.4 })),
        parts: censorParts.value,
        precise: censorPrecise.value,
        faceGuard: censorFace.value,
        faceGuardMale: censorFaceMale.value,
        shape: censorShape.value,
        mode: censorMode.value,
        dilate: censorDilate.value,
        strength: 1_000_000,
        minBlock: effectPixels(),
      });
      hits += out.hits;
      block = out.block;
      const kept = { ...src, sourceDataUrl: src.sourceDataUrl || src.dataUrl, block: out.block || src.block };
      if (!out.hits) {
        untouched += 1;
        note = out.note || note;
        outs.push(kept);
      } else {
        outs.push({ ...kept, path: out.path, dataUrl: out.dataUrl, censored: true });
      }
    }
  });
  extra.value = outs;
  if (reviewOn.value) {
    reviewDirty = false;
    reviewIndex = -1;
    await nextTick();
    await loadReview();
  }
  const censoredCount = outs.length - untouched;
  const grain = block ? (censorMode.value === "blur" ? `，模糊 ${block}` : `，马赛克颗粒 ${block} 像素`) : "";
  const missed = untouched && censoredCount ? `，${untouched} 张没有需要打码` : "";
  const base = censoredCount
    ? `已打码 ${censoredCount} 张，检出 ${hits} 处${grain}${missed}`
    : (note || "没有检出勾选的部位");
  app.status = `${base}。还没写入目录，可以人工审核补漏或擦除，再点保存到目录。`;
}

async function saveMosaicDirs() {
  if (reviewOn.value) await commitReview();
  if (!extra.value.length) return;
  if (!mosaicSaveDir.value.trim() && !mosaicOutDir.value.trim()) {
    app.status = "先选择保存目录或输出目录";
    return;
  }
  const plain = extra.value.filter((item) => !item.censored).length;
  await run(async () => {
    const saved = await exportMosaic(extra.value);
    if (!saved) app.status = "先选择保存目录或输出目录";
    else if (saved === "没有可保存的图片") app.status = "没有可保存的图片";
    else app.status = `已复制到${saved}${plain ? `，含 ${plain} 张没有打码的` : ""}，并清除了元数据`;
  });
}

const reviewOn = ref(false);
const previewTitle = computed(() => {
  if (reviewOn.value && store.tab === "mosaic") return "人工审核 · 补漏或擦掉多打的";
  if (store.tab === "restore") return "伪装图 · 要原文件";
  if (store.tab === "meta") return "已去元数据的预览";
  if (store.tab === "noise") return "加杂色后的预览";
  if (store.tab === "sign") return "在图上拖动签名";
  return "当前图片";
});
const previewEmpty = computed(() => {
  if (store.tab === "restore") return "拖进来或 Ctrl+V 的必须是伪装 PNG 文件";
  if (store.tab === "mosaic") return "可以一次放进多张，或选整个文件夹。打码后先审核，再保存到目录。";
  if (store.tab === "noise") return "放进图片后点添加杂色。可以一次放多张，或选整个文件夹，Ctrl+V 也能贴图。";
  if (store.tab === "sign") return "放进图片后，写艺术字或选一张 PNG，拖到要签名的位置。";
  return "Ctrl+V 可以贴图。生成图放进来会清掉提示词和透明通道隐写";
});
const previewPathLabel = computed(() => {
  const file = previewFile.value;
  if (!file) return "";
  if (store.tab === "sign" && file.signed) {
    const index = Math.min(metaActive.value, Math.max(extra.value.length - 1, 0));
    return `已签名。保存到位置后按顺序写成 ${numberedName(index, extra.value.length)}.png`;
  }
  return file.path;
});
const brushMode = ref<"add" | "erase">("add");
const brushShape = ref<"round" | "square">("round");
const brushRadius = ref(36);
const reviewZoom = ref(1);
const reviewPan = ref({ x: 0, y: 0 });
const reviewBlock = ref(6);
const reviewCanvas = ref<HTMLCanvasElement | null>(null);
const brushCursor = ref({ show: false, x: 0, y: 0, d: 36, round: true });
let reviewIndex = -1;
let reviewToken = 0;
let reviewSaveToken = 0;
let reviewDirty = false;
let painting = false;
let panning = false;
let panOrigin = { x: 0, y: 0, px: 0, py: 0 };
let lastDab: { x: number; y: number } | null = null;
let originCanvas: HTMLCanvasElement | null = null;
let blurCanvas: HTMLCanvasElement | null = null;
let blurKey = "";
const blockColors = new Map<string, [number, number, number]>();
watch([censorMode, censorMosaicBlock, censorBlurRadius], syncReviewEffect);
const reviewUndo: ImageData[] = [];

function syncReviewEffect() {
  reviewBlock.value = effectPixels();
  blurCanvas = null;
  blurKey = "";
  blockColors.clear();
}

function loadHtmlImage(src: string) {
  return new Promise<HTMLImageElement>((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error("图片读不出来"));
    img.src = src;
  });
}

function fitReviewCanvas() {
  const canvas = reviewCanvas.value;
  const view = canvas?.parentElement;
  if (!canvas || !view || !canvas.width) return;
  const maxW = Math.max(1, view.clientWidth - 16);
  const maxH = Math.max(1, view.clientHeight - 16);
  const scale = Math.min(maxW / canvas.width, maxH / canvas.height) * reviewZoom.value;
  canvas.style.width = `${Math.max(1, Math.floor(canvas.width * scale))}px`;
  canvas.style.height = `${Math.max(1, Math.floor(canvas.height * scale))}px`;
  canvas.style.transform = `translate(calc(-50% + ${reviewPan.value.x}px), calc(-50% + ${reviewPan.value.y}px))`;
}

async function loadReview() {
  const token = ++reviewToken;
  await commitReview();
  if (token !== reviewToken || !reviewOn.value) return;
  const index = Math.min(metaActive.value, extra.value.length - 1);
  const item = extra.value[index];
  const canvas = reviewCanvas.value;
  if (!item || !canvas) return;
  reviewIndex = index;
  reviewDirty = false;
  reviewZoom.value = 1;
  reviewPan.value = { x: 0, y: 0 };
  reviewUndo.length = 0;
  blockColors.clear();
  blurCanvas = null;
  blurKey = "";
  const baseUrl = pictureForNext(item);
  const source = await loadHtmlImage(baseUrl);
  const current = item.dataUrl === baseUrl ? source : await loadHtmlImage(item.dataUrl);
  if (token !== reviewToken) return;
  originCanvas = document.createElement("canvas");
  originCanvas.width = source.naturalWidth;
  originCanvas.height = source.naturalHeight;
  originCanvas.getContext("2d")?.drawImage(source, 0, 0);
  canvas.width = current.naturalWidth;
  canvas.height = current.naturalHeight;
  reviewBlock.value = effectPixels();
  canvas.getContext("2d", { willReadFrequently: true })?.drawImage(current, 0, 0);
  fitReviewCanvas();
}

async function commitReview() {
  const canvas = reviewCanvas.value;
  const index = reviewIndex;
  if (!reviewDirty || !canvas || index < 0) return;
  reviewDirty = false;
  const saveToken = reviewSaveToken;
  const dataUrl = canvas.toDataURL("image/png");
  const saved = await censorSavePng(dataUrl);
  if (saveToken !== reviewSaveToken) return;
  const current = extra.value[index];
  if (!current) return;
  extra.value = extra.value.map((item, i) =>
    i === index ? { ...item, path: saved.path, dataUrl: saved.dataUrl, censored: true, block: reviewBlock.value } : item,
  );
}

async function openReview() {
  if (!extra.value.length) return;
  reviewOn.value = true;
  const item = extra.value[Math.min(metaActive.value, extra.value.length - 1)];
  if (item) metaPicked.value = [item.id];
  await nextTick();
  await loadReview();
  app.status = "人工审核：滚轮放大，右键拖动画面。画笔补漏，橡皮去掉多盖的。审完点保存到目录。";
}

async function saveReviewed() {
  await commitReview();
  await saveMosaicDirs();
}

function rememberStroke() {
  const canvas = reviewCanvas.value;
  const ctx = canvas?.getContext("2d");
  if (!canvas || !ctx) return;
  reviewUndo.push(ctx.getImageData(0, 0, canvas.width, canvas.height));
  if (reviewUndo.length > 12) reviewUndo.shift();
}

function undoReview() {
  const canvas = reviewCanvas.value;
  const ctx = canvas?.getContext("2d");
  const prev = reviewUndo.pop();
  if (!canvas || !ctx || !prev) return;
  ctx.putImageData(prev, 0, 0);
  reviewDirty = true;
  void commitReview();
}

async function closeReview() {
  await commitReview();
  reviewOn.value = false;
  reviewIndex = -1;
  brushCursor.value = { ...brushCursor.value, show: false };
}

function stepReview(delta: number) {
  if (!extra.value.length) return;
  const next = Math.min(extra.value.length - 1, Math.max(0, metaActive.value + delta));
  if (next === metaActive.value) return;
  metaActive.value = next;
  const item = extra.value[next];
  if (item) metaPicked.value = [item.id];
}

function boxBlur(src: ImageData, radius: number) {
  const { width: w, height: h, data } = src;
  const tmp = new Uint8ClampedArray(data.length);
  const out = new Uint8ClampedArray(data.length);
  const rad = Math.max(1, radius);
  for (let y = 0; y < h; y += 1) {
    let r = 0;
    let g = 0;
    let b = 0;
    let n = 0;
    const init = Math.min(w - 1, rad);
    for (let x = 0; x <= init; x += 1) {
      const i = (y * w + x) * 4;
      r += data[i];
      g += data[i + 1];
      b += data[i + 2];
      n += 1;
    }
    for (let x = 0; x < w; x += 1) {
      const oi = (y * w + x) * 4;
      tmp[oi] = Math.floor(r / n);
      tmp[oi + 1] = Math.floor(g / n);
      tmp[oi + 2] = Math.floor(b / n);
      tmp[oi + 3] = 255;
      const remove = x - rad;
      const add = x + rad + 1;
      if (remove >= 0) {
        const i = (y * w + remove) * 4;
        r -= data[i];
        g -= data[i + 1];
        b -= data[i + 2];
        n -= 1;
      }
      if (add < w) {
        const i = (y * w + add) * 4;
        r += data[i];
        g += data[i + 1];
        b += data[i + 2];
        n += 1;
      }
    }
  }
  for (let x = 0; x < w; x += 1) {
    let r = 0;
    let g = 0;
    let b = 0;
    let n = 0;
    const init = Math.min(h - 1, rad);
    for (let y = 0; y <= init; y += 1) {
      const i = (y * w + x) * 4;
      r += tmp[i];
      g += tmp[i + 1];
      b += tmp[i + 2];
      n += 1;
    }
    for (let y = 0; y < h; y += 1) {
      const oi = (y * w + x) * 4;
      out[oi] = Math.floor(r / n);
      out[oi + 1] = Math.floor(g / n);
      out[oi + 2] = Math.floor(b / n);
      out[oi + 3] = 255;
      const remove = y - rad;
      const add = y + rad + 1;
      if (remove >= 0) {
        const i = (remove * w + x) * 4;
        r -= tmp[i];
        g -= tmp[i + 1];
        b -= tmp[i + 2];
        n -= 1;
      }
      if (add < h) {
        const i = (add * w + x) * 4;
        r += tmp[i];
        g += tmp[i + 1];
        b += tmp[i + 2];
        n += 1;
      }
    }
  }
  return new ImageData(out, w, h);
}

function ensureBlurCanvas() {
  const source = originCanvas;
  if (!source) return null;
  const radius = Math.max(1, reviewBlock.value);
  const key = `${source.width}x${source.height}:${radius}`;
  if (blurCanvas && blurKey === key) return blurCanvas;
  const src = source.getContext("2d", { willReadFrequently: true })?.getImageData(0, 0, source.width, source.height);
  if (!src) return null;
  const canvas = document.createElement("canvas");
  canvas.width = source.width;
  canvas.height = source.height;
  canvas.getContext("2d")?.putImageData(boxBlur(src, radius), 0, 0);
  blurCanvas = canvas;
  blurKey = key;
  return canvas;
}

function blockAverage(px: number, py: number) {
  const block = Math.max(1, reviewBlock.value);
  const bx = Math.floor(px / block);
  const by = Math.floor(py / block);
  const key = `${bx},${by}`;
  const cached = blockColors.get(key);
  if (cached) return cached;
  const source = originCanvas;
  if (!source) return [0, 0, 0] as [number, number, number];
  const x = bx * block;
  const y = by * block;
  const bw = Math.min(block, source.width - x);
  const bh = Math.min(block, source.height - y);
  const data = source.getContext("2d")?.getImageData(x, y, Math.max(1, bw), Math.max(1, bh)).data;
  if (!data) return [0, 0, 0] as [number, number, number];
  let r = 0;
  let g = 0;
  let b = 0;
  let n = 0;
  for (let i = 0; i < data.length; i += 4) {
    r += data[i];
    g += data[i + 1];
    b += data[i + 2];
    n += 1;
  }
  const color: [number, number, number] = [Math.round(r / n), Math.round(g / n), Math.round(b / n)];
  blockColors.set(key, color);
  return color;
}

function imagePoint(ev: PointerEvent) {
  const canvas = reviewCanvas.value;
  if (!canvas) return null;
  const rect = canvas.getBoundingClientRect();
  if (!rect.width || !rect.height) return null;
  return {
    x: ((ev.clientX - rect.left) / rect.width) * canvas.width,
    y: ((ev.clientY - rect.top) / rect.height) * canvas.height,
  };
}

function moveBrushCursor(ev: { clientX: number; clientY: number }) {
  const canvas = reviewCanvas.value;
  if (!canvas) return;
  const rect = canvas.getBoundingClientRect();
  const scale = rect.width / Math.max(1, canvas.width);
  brushCursor.value = {
    show: true,
    x: ev.clientX,
    y: ev.clientY,
    d: Math.max(8, brushRadius.value * 2 * scale),
    round: brushShape.value === "round",
  };
}

function onReviewWheel(ev: WheelEvent) {
  if (store.tab === "sign") {
    signScale.value = clampSignScale(signKind.value, signScale.value * (ev.deltaY < 0 ? 1.06 : 1 / 1.06));
    return;
  }
  if (!reviewOn.value || store.tab !== "mosaic") return;
  ev.preventDefault();
  const factor = ev.deltaY < 0 ? 1.15 : 1 / 1.15;
  reviewZoom.value = Math.min(8, Math.max(1, reviewZoom.value * factor));
  if (reviewZoom.value <= 1.01) {
    reviewZoom.value = 1;
    reviewPan.value = { x: 0, y: 0 };
  }
  fitReviewCanvas();
  moveBrushCursor(ev);
}

function dab(cx: number, cy: number) {
  const canvas = reviewCanvas.value;
  const source = originCanvas;
  if (!canvas || !source) return;
  const radius = Math.max(1, brushRadius.value);
  const x0 = Math.max(0, Math.floor(cx - radius));
  const y0 = Math.max(0, Math.floor(cy - radius));
  const x1 = Math.min(canvas.width, Math.ceil(cx + radius));
  const y1 = Math.min(canvas.height, Math.ceil(cy + radius));
  const w = x1 - x0;
  const h = y1 - y0;
  if (w <= 0 || h <= 0) return;
  const ctx = canvas.getContext("2d", { willReadFrequently: true });
  const orig = source.getContext("2d", { willReadFrequently: true });
  if (!ctx || !orig) return;
  const work = ctx.getImageData(x0, y0, w, h);
  const layer = brushMode.value === "add" && censorMode.value === "blur" ? ensureBlurCanvas() : null;
  const blurred = layer && layer.width === canvas.width && layer.height === canvas.height
    ? layer.getContext("2d")?.getImageData(x0, y0, w, h)
    : null;
  const base = brushMode.value === "erase" ? orig.getImageData(x0, y0, w, h) : blurred;
  const r2 = radius * radius;
  for (let y = 0; y < h; y += 1) {
    for (let x = 0; x < w; x += 1) {
      const dx = x0 + x + 0.5 - cx;
      const dy = y0 + y + 0.5 - cy;
      const inside = brushShape.value === "square" ? Math.abs(dx) <= radius && Math.abs(dy) <= radius : dx * dx + dy * dy <= r2;
      if (!inside) continue;
      const i = (y * w + x) * 4;
      if (base) {
        work.data[i] = base.data[i];
        work.data[i + 1] = base.data[i + 1];
        work.data[i + 2] = base.data[i + 2];
        work.data[i + 3] = 255;
      } else if (censorMode.value !== "blur") {
        const color = blockAverage(x0 + x, y0 + y);
        work.data[i] = color[0];
        work.data[i + 1] = color[1];
        work.data[i + 2] = color[2];
        work.data[i + 3] = 255;
      }
    }
  }
  ctx.putImageData(work, x0, y0);
  reviewDirty = true;
}

function strokeTo(x: number, y: number) {
  if (!lastDab) {
    dab(x, y);
    lastDab = { x, y };
    return;
  }
  const dx = x - lastDab.x;
  const dy = y - lastDab.y;
  const dist = Math.hypot(dx, dy);
  const step = Math.max(1, brushRadius.value / 4);
  const count = Math.max(1, Math.ceil(dist / step));
  for (let i = 1; i <= count; i += 1) dab(lastDab.x + (dx * i) / count, lastDab.y + (dy * i) / count);
  lastDab = { x, y };
}

function onBrushDown(ev: PointerEvent) {
  if (!reviewOn.value) return;
  (ev.currentTarget as HTMLElement).setPointerCapture(ev.pointerId);
  if (ev.button === 1 || ev.button === 2) {
    panning = true;
    panOrigin = { x: ev.clientX, y: ev.clientY, px: reviewPan.value.x, py: reviewPan.value.y };
    return;
  }
  if (ev.button !== 0) return;
  painting = true;
  lastDab = null;
  rememberStroke();
  moveBrushCursor(ev);
  const point = imagePoint(ev);
  if (point) strokeTo(point.x, point.y);
}

function onBrushMove(ev: PointerEvent) {
  if (!reviewOn.value) return;
  moveBrushCursor(ev);
  if (panning) {
    reviewPan.value = {
      x: panOrigin.px + ev.clientX - panOrigin.x,
      y: panOrigin.py + ev.clientY - panOrigin.y,
    };
    fitReviewCanvas();
    return;
  }
  if (!painting) return;
  const point = imagePoint(ev);
  if (point) strokeTo(point.x, point.y);
}

function onBrushUp(ev: PointerEvent) {
  if (panning) {
    panning = false;
    return;
  }
  if (!painting) return;
  painting = false;
  const point = imagePoint(ev);
  if (point) strokeTo(point.x, point.y);
  lastDab = null;
  void commitReview();
}

watch(metaActive, () => {
  if (reviewOn.value) void loadReview();
});
watch(() => store.tab, (tab) => {
  if (tab !== "mosaic" && reviewOn.value) void closeReview();
});
watch([extra, metaActive, metaPicked, () => store.tab], rememberQueue, { deep: true });

function onReviewKey(ev: KeyboardEvent) {
  if (!reviewOn.value || store.tab !== "mosaic") return;
  const target = ev.target as HTMLElement | null;
  if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.tagName === "SELECT")) return;
  if (ev.key === "ArrowLeft") {
    ev.preventDefault();
    stepReview(-1);
  } else if (ev.key === "ArrowRight") {
    ev.preventDefault();
    stepReview(1);
  } else if (ev.key === "b" || ev.key === "B") brushMode.value = "add";
  else if (ev.key === "e" || ev.key === "E") brushMode.value = "erase";
  else if (ev.key === "[") brushRadius.value = Math.max(4, brushRadius.value - 4);
  else if (ev.key === "]") brushRadius.value = Math.min(180, brushRadius.value + 4);
  else if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "z" && !ev.shiftKey) {
    ev.preventDefault();
    undoReview();
  }
}

let timer = 0;
let lastTick = 0;
function onWindowResize() {
  fitReviewCanvas();
  fontMenu.value = false;
  if (store.tab === "sign") void paintSignPreview();
}

onMounted(() => {
  void restoreQueue();
  void bootSigns();
  window.addEventListener("pagehide", flushQueue);
  window.addEventListener("paste", onPaste);
  window.addEventListener("copy", onCopyShortcut);
  window.addEventListener("pointerdown", onWebpMenuAway);
  window.addEventListener("keydown", onReviewKey);
  window.addEventListener("keydown", onWebpMenuKey);
  window.addEventListener("resize", onWindowResize);
  timer = window.setInterval(() => {
    const item = selected.value;
    if (!item || item.frames.length < 2) return;
    const now = Date.now();
    if (now - lastTick < Math.max(50, item.delayMs)) return;
    lastTick = now;
    frameIndex.value = (frameIndex.value + 1) % item.frames.length;
  }, 40);
});
onUnmounted(() => {
  flushQueue();
  window.removeEventListener("pagehide", flushQueue);
  window.removeEventListener("paste", onPaste);
  window.removeEventListener("copy", onCopyShortcut);
  window.removeEventListener("pointerdown", onWebpMenuAway);
  window.removeEventListener("keydown", onReviewKey);
  window.removeEventListener("keydown", onWebpMenuKey);
  window.removeEventListener("resize", onWindowResize);
  window.clearInterval(timer);
});
</script>

<template>
  <div class="page">
    <div class="tabs">
      <button v-for="item in tabs" :key="item.id" type="button" :class="{ on: store.tab === item.id }" @click="store.tab = item.id; localStorage.setItem(TAB_KEY, item.id)">{{ item.label }}</button>
    </div>

    <template v-if="store.tab === 'disguise'">
      <div class="toolbar">
        <button type="button" :class="{ on: store.coverMode === 'default' }" @click="store.coverMode = 'default'; store.invalidate()">内置封面</button>
        <button type="button" :class="{ on: store.coverMode === 'custom' }" @click="store.coverMode = 'custom'">自定义封面</button>
        <input v-if="store.coverMode === 'default'" v-model="store.coverTitle" class="grow" placeholder="主标题" @change="store.invalidate()" />
        <input v-if="store.coverMode === 'default'" v-model="store.coverSubtitle" class="grow" placeholder="副标题，可空" @change="store.invalidate()" />
        <button v-else type="button" @click="fromPicker('cover')">选封面</button>
        <label v-if="store.coverMode === 'custom'" class="file">本地封面<input type="file" accept="image/*" @change="fromFiles(($event.target as HTMLInputElement).files, 'cover')" /></label>
        <label class="color">多余边 <input v-model="store.padColor" type="color" @change="store.invalidate()" /></label>
        <label class="swallow">
          <input v-model="antiSwallow" type="checkbox" />
          <span>
            <b>防吞序号：每次伪装/导出随机换号 000~999</b>
            <small>(同一张图重复发会被 QQ 吞，随机换号可避开；推荐开启)</small>
          </span>
        </label>
        <input v-model="nameDraft" class="name" placeholder="导出文件名" @change="applyName" />
        <button type="button" @click="fromPicker('reals')">加真图</button>
        <label class="file">本地真图<input type="file" accept="image/*" multiple @change="fromFiles(($event.target as HTMLInputElement).files, 'reals')" /></label>
        <span class="spacer" />
        <button type="button" class="primary" :disabled="busy" @click="disguiseCurrent(false)">伪装当前</button>
        <button type="button" class="primary" :disabled="busy" @click="copyCurrent">复制图片</button>
        <button type="button" :disabled="busy || !store.items.length" @click="disguiseAll">全部伪装</button>
      </div>

      <div class="stage">
        <article class="pane">
          <b>对方视角 · 不点开时</b>
          <div class="view" @click="reveal('apng-cover')" @contextmenu="onCopyApng">
            <img v-if="coverPreview && visible('apng-cover')" :src="coverPreview" alt="" draggable="false" @dragstart.prevent />
            <p v-else-if="stealthOn && coverPreview">显示</p>
            <p v-else>队列里选一张真图后，这里显示聊天缩略图。右键或「复制图片」会复制伪装 APNG 文件。</p>
          </div>
        </article>
        <article class="pane">
          <b>点开效果 · {{ selected && selected.frames.length > 1 ? `${selected.frames.length} 帧` : "真图" }}</b>
          <div class="view" @click="reveal('apng-real')" @contextmenu="onCopyApng">
            <img v-if="realPreview && visible('apng-real')" :src="realPreview" alt="" draggable="false" @dragstart.prevent />
            <p v-else-if="stealthOn && realPreview">显示</p>
            <p v-else>Ctrl+V 或从生成页丢进来。进来就会清掉提示词和隐写</p>
              </div>
        </article>
            </div>

      <div class="queue-bar">
        <span>队列 {{ store.items.length }}/150</span>
        <button type="button" :disabled="!selected" @click="selected && store.moveItem(selected.id, -1)">上移</button>
        <button type="button" :disabled="!selected" @click="selected && store.moveItem(selected.id, 1)">下移</button>
        <button type="button" :disabled="!selected" @click="selected && store.removeItem(selected.id)">删除</button>
        <button type="button" :disabled="!store.items.length" @click="store.clearItems()">清空</button>
        <button type="button" :disabled="!store.items.length" @click="sendQueueToGif">队列合成 GIF</button>
        <em v-if="selected?.outPath">{{ selected.outPath }}</em>
        <em v-else-if="selected?.error">{{ selected.error }}</em>
          </div>
      <div class="queue">
        <button
          v-for="(item, i) in store.items"
          :key="item.id"
          type="button"
          class="shot"
          :class="[item.status, { on: selected?.id === item.id }]"
          @click="reveal('shot:' + item.id); store.selectedId = item.id"
        >
          <img v-if="visible('shot:' + item.id)" :src="item.dataUrl" alt="" />
          <span v-else class="hold">显示</span>
          <i>{{ i + 1 }}{{ item.frames.length > 1 ? ` · ${item.frames.length}帧` : "" }}</i>
        </button>
        <p v-if="!store.items.length" class="empty">还没有真图</p>
      </div>
    </template>

    <template v-else-if="store.tab === 'webp'">
      <div class="toolbar">
        <label class="file">选择封面<input type="file" accept="image/*" @change="onWebpCoverFile($event)" /></label>
        <button type="button" :disabled="!store.webpCover" @click="clearWebpCover">清除封面</button>
        <label class="file">添加真图<input type="file" accept="image/*" multiple @change="onWebpRealFiles($event)" /></label>
        <button type="button" @click="addWebpFromFolder">选文件夹</button>
        <span class="spacer" />
        <button type="button" class="primary" :disabled="busy" @click="runWebpBatch">开始批量生成</button>
        <button type="button" :disabled="!busy" @click="webpCancel = true">停止</button>
      </div>
      <div class="stage webp-stage">
        <article class="pane">
          <b>封面 · 不点开时{{ store.webpCover ? ` · ${store.webpCover.name}` : "" }}</b>
          <div class="view" @click="reveal('webp-cover')" @dragover.prevent @drop.prevent="onWebpCoverDrop" @contextmenu="openWebpMenu($event)">
            <img v-if="store.webpCover && visible('webp-cover')" :src="store.webpCover.dataUrl" alt="" draggable="false" @dragstart.prevent />
            <p v-else-if="stealthOn && store.webpCover">显示</p>
            <p v-else>拖一张封面到这里。选好后会记住。右键弹出菜单再复制</p>
          </div>
        </article>
        <article class="pane">
          <b>真图 · {{ selected ? selected.name : "点开后" }} · {{ store.items.length }} 张</b>
          <div class="view" @click="reveal('webp-real')" @dragover.prevent @drop.prevent="onWebpDrop" @contextmenu="openWebpMenu($event)">
            <img v-if="selected && visible('webp-real')" :src="selected.dataUrl" alt="" draggable="false" @dragstart.prevent />
            <p v-else-if="stealthOn && selected">显示</p>
            <p v-else>Ctrl+V 粘贴真图。右键弹出菜单，选复制图片</p>
          </div>
        </article>
      </div>
      <div class="queue-bar">
        <span>队列 {{ store.items.length }}/150</span>
        <button type="button" :disabled="!selected" @click="selected && store.moveItem(selected.id, -1)">上移</button>
        <button type="button" :disabled="!selected" @click="selected && store.moveItem(selected.id, 1)">下移</button>
        <button type="button" :disabled="!selected" @click="selected && store.removeItem(selected.id)">删除</button>
        <button type="button" :disabled="!store.items.length" @click="store.clearItems()">清空</button>
        <button type="button" class="primary" :disabled="!store.webpCover || !selected" @click="copyWebpComposite()">复制图片</button>
      </div>
      <div class="queue">
        <div
          v-for="(item, index) in store.items"
          :key="item.id"
          class="shot"
          role="button"
          tabindex="0"
          :class="{ on: selected?.id === item.id }"
          :title="item.name"
          @click="reveal('shot:' + item.id); store.selectedId = item.id"
          @contextmenu="openWebpMenu($event, item)"
        >
          <img v-if="visible('shot:' + item.id)" :src="item.dataUrl" alt="" draggable="false" @dragstart.prevent />
          <span v-else class="hold">显示</span>
          <i>{{ String(index + 1).padStart(2, "0") }}</i>
        </div>
        <p v-if="!store.items.length" class="empty">Ctrl+V 粘贴真图。右键缩略图会弹出菜单，再选复制图片。</p>
      </div>
      <div class="toolbar">
        <span>封面按真图留边</span>
        <label>画质 {{ webpQuality }}<input v-model.number="webpQuality" type="range" min="1" max="100" step="1" /></label>
        <label>停留<input v-model.number="webpDelay" type="number" min="20" max="600000" step="1000" /> ms</label>
        <label class="color">留边<input v-model="store.padColor" type="color" /></label>
        <input v-model="webpDir" class="grow webp-dir" placeholder="输出目录" @change="localStorage.setItem('nai-webp-out-dir', webpDir)" />
        <button type="button" @click="chooseWebpDir">浏览</button>
        <button type="button" :disabled="!webpDir" @click="apngOpenDir(webpDir)">打开目录</button>
      </div>
      <pre class="webp-log">{{ webpLog || "每张真图各出一张 WebP。缩略图是封面，点开是真图。画质 100 为无损，完成后会还原最后一张核对。" }}</pre>
    </template>

    <template v-else-if="store.tab === 'gif'">
      <div class="toolbar">
        <button type="button" @click="fromPicker('gif')">加帧</button>
        <label class="file">本地帧<input type="file" accept="image/*" multiple @change="fromFiles(($event.target as HTMLInputElement).files, 'gif')" /></label>
        <label>间隔 <input v-model.number="store.delayMs" type="number" min="50" step="50" /> ms</label>
        <label class="color">多余边 <input v-model="store.padColor" type="color" /></label>
        <label class="swallow">
          <input v-model="antiSwallow" type="checkbox" />
          <span>
            <b>防吞序号：每次导出随机换号 000~999</b>
            <small>(同一张图重复发会被 QQ 吞，随机换号可避开；推荐开启)</small>
          </span>
        </label>
        <button type="button" :class="{ on: !store.fitFirst }" @click="store.fitFirst = false">按最大图</button>
        <button type="button" :class="{ on: store.fitFirst }" @click="store.fitFirst = true">按第一张</button>
        <span class="spacer" />
        <button type="button" class="primary" :disabled="busy || store.gifFrames.length < 2" @click="makeGif">导出 GIF</button>
        <button type="button" class="primary" :disabled="busy || store.gifFrames.length < 2" @click="copyGif">复制 GIF</button>
        <button type="button" @click="sendGifToDisguise">加入伪装</button>
        <button type="button" @click="store.clearGif()">清空</button>
      </div>
      <div class="stage single">
        <article class="pane">
          <b>循环预览 · {{ store.gifFrames.length }} 帧</b>
          <div class="view">
            <img v-if="store.gifFrames[0]" :src="store.gifFrames[0].dataUrl" alt="" />
            <p v-else>至少 2 张图。尺寸不同会等比放进同一画布，空边用多余边颜色</p>
          </div>
        </article>
      </div>
      <div class="queue">
        <div v-for="item in store.gifFrames" :key="item.id" class="shot static">
          <img :src="item.dataUrl" alt="" />
          <span>
            <button type="button" @click="store.moveGif(item.id, -1)">↑</button>
            <button type="button" @click="store.moveGif(item.id, 1)">↓</button>
            <button type="button" @click="store.removeGif(item.id)">删</button>
          </span>
          </div>
        </div>
    </template>

    <template v-else>
      <div class="toolbar">
        <button type="button" @click="fromPicker(store.tab)">选图片</button>
        <label class="file">本地文件<input type="file" accept="image/*" multiple @change="fromFiles(($event.target as HTMLInputElement).files, store.tab)" /></label>
        <button v-if="keepsQueue(store.tab)" type="button" :disabled="busy" @click="fromMosaicFolder">选文件夹</button>
        <button v-if="isImageQueue(store.tab)" type="button" :disabled="extra.length < 2" @click="reverseExtra">倒序</button>
        <button v-if="isImageQueue(store.tab)" type="button" :disabled="!extra.length" @click="deleteCurrent">删除当前</button>
        <button v-if="keepsQueue(store.tab)" type="button" :disabled="!extra.length" @click="clearExtra">清空</button>
        <span class="spacer" />
        <button v-if="store.tab === 'restore'" type="button" class="primary" :disabled="busy" @click="restore">
          {{ extra.length > 1 ? `还原全部 ${extra.length}` : "还原当前" }}
        </button>
        <button v-else-if="store.tab === 'meta'" type="button" class="primary" :disabled="busy" @click="strip">
          {{ extra.length > 1 ? `清除全部 ${extra.length}` : "清除并保存" }}
        </button>
        <button v-if="store.tab === 'meta'" type="button" :disabled="busy" @click="chooseSaveDir">选择保存位置</button>
        <span v-if="store.tab === 'meta'" class="save-dir" :title="saveDir">{{ saveDir ? saveDirLabel : "未选择" }}</span>
        <button v-if="store.tab === 'meta'" type="button" :disabled="busy || !readyToFile" @click="saveToFolders">
          保存到此位置
        </button>
        <template v-if="store.tab === 'noise'">
          <button type="button" :disabled="busy" @click="chooseGrainDir">保存位置</button>
          <span class="save-dir" :title="grainSaveDir">{{ grainSaveDir ? grainSaveLabel : "未选择" }}</span>
          <button type="button" :disabled="busy || !extra.some((item) => item.grained)" @click="saveGrain">保存到此位置</button>
          <button type="button" :disabled="busy || !extra.some((item) => item.grained)" @click="sendGrainedTo('meta')">放入清除元数据</button>
          <button type="button" :disabled="busy || !extra.some((item) => item.grained)" @click="sendGrainedTo('mosaic')">放入打码</button>
          <button type="button" class="primary" :disabled="busy || !extra.length" @click="addGrain">
            {{ extra.length > 1 ? `给全部 ${extra.length} 张加杂色` : "添加杂色" }}
          </button>
        </template>
        <template v-if="store.tab === 'mosaic'">
          <button type="button" :disabled="busy" @click="chooseMosaicDir('save')">保存目录</button>
          <span class="save-dir" :title="mosaicSaveDir">{{ mosaicSaveDir ? mosaicSaveLabel : "未选择" }}</span>
          <button type="button" :disabled="busy" @click="chooseMosaicDir('out')">输出目录</button>
          <span class="save-dir" :title="mosaicOutDir">{{ mosaicOutDir ? mosaicOutLabel : "未选择" }}</span>
          <button type="button" :disabled="busy || !extra.length" @click="saveMosaicDirs">保存到目录</button>
          <button type="button" class="primary" :disabled="busy || !extra.length" @click="mosaic">
            {{ extra.length > 1 ? `打码全部 ${extra.length}` : "自动打码" }}
          </button>
          <button type="button" :class="{ on: reviewOn }" :disabled="!extra.length" @click="reviewOn ? closeReview() : openReview()">
            {{ reviewOn ? "退出审核" : "人工审核" }}
          </button>
        </template>
        <template v-if="store.tab === 'sign'">
          <button type="button" :disabled="busy" @click="chooseSignDir">保存位置</button>
          <span class="save-dir" :title="signSaveDir">{{ signSaveDir ? signSaveLabel : "未选择" }}</span>
          <button type="button" :disabled="busy || !extra.some((item) => item.signed && item.path)" @click="saveSigned">保存到此位置</button>
          <button type="button" class="primary" :disabled="busy || !extra.length" @click="applySign(false)">给当前图签名</button>
          <button v-if="extra.length > 1" type="button" :disabled="busy" @click="applySign(true)">给全部 {{ extra.length }} 张签名</button>
        </template>
      </div>
      <div v-if="store.tab === 'noise'" class="censor">
        <label>强度 <input v-model.number="grainAmount" type="number" min="1" max="80" /></label>
        <label>颗粒 <input v-model.number="grainSize" type="number" min="1" max="12" /> 像素</label>
        <button type="button" :class="{ on: grainColor }" @click="grainColor = true">彩色杂色</button>
        <button type="button" :class="{ on: !grainColor }" @click="grainColor = false">单色噪点</button>
        <span class="hint">彩色会分别扰动红、绿、蓝，单色只改明暗。强度 1 很轻，18 左右能看出来，80 很重。颗粒 1 是细点，数字越大颗粒越粗。再点一次按原图重加，不会叠两层。加完可以放进清除元数据或打码，后面用的是这张杂色图。</span>
      </div>
      <div v-if="store.tab === 'sign'" class="censor sign-bar">
        <button type="button" :class="{ on: signKind === 'text' }" @click="pickSignKind('text')">艺术字</button>
        <button type="button" :class="{ on: signKind === 'png' }" @click="pickSignKind('png')">PNG 图片</button>
        <template v-if="signKind === 'text'">
          <input v-model="signText" class="sign-text" placeholder="要写的签名" />
          <div class="font-pick">
            <button ref="fontButton" type="button" class="font-current" @click.stop="toggleFontMenu">
              <strong :style="{ fontFamily: fontFamilyCss(signFont) }">{{ fontSample(currentSignFont) }}</strong>
              <small>{{ currentSignFont?.label || "字体" }}</small>
            </button>
            <div v-if="fontMenu" class="font-menu" :style="fontMenuBox" @click.stop>
              <section v-for="group in fontGroups" :key="group.label">
                <b>{{ group.label }}</b>
                <button
                  v-for="font in group.fonts"
                  :key="`${font.id}:${fontTick}`"
                  type="button"
                  :class="{ on: font.family === signFont }"
                  @click="chooseFont(font)"
                >
                  <em :style="{ fontFamily: fontFamilyCss(font.family) }">{{ fontSample(font) }}</em>
                  <small>{{ font.label }}{{ fontCoversLatinOnly(font) ? " · 仅英文" : "" }}</small>
                </button>
              </section>
            </div>
          </div>
          <label class="file">上传字体<input type="file" accept=".ttf,.otf,.woff,.woff2,font/ttf,font/otf" @change="onSignFontFile" /></label>
          <button v-if="signFont.startsWith('nai-sign-')" type="button" @click="removeCurrentFont">去掉这款字体</button>
          <label class="color">颜色 <input v-model="signColor" type="color" /></label>
          <button type="button" :class="{ on: signStroke }" @click="signStroke = !signStroke">描边</button>
        </template>
        <template v-else>
          <label class="file">选择 PNG<input type="file" accept="image/png,image/*" @change="onSignPng" /></label>
          <span v-if="signPngName">{{ signPngName }}</span>
        </template>
        <label>{{ signKind === 'png' ? '宽度' : '字号' }}
          <input v-model.number="signScale" type="range" :min="signKind === 'png' ? 0.06 : 0.025" :max="signKind === 'png' ? 0.85 : 0.36" step="0.005" />
        </label>
        <label>不透明度
          <input v-model.number="signOpacity" type="range" min="0.15" max="1" step="0.01" />
        </label>
        <input v-model="signName" class="name" placeholder="签名名称" />
        <button type="button" @click="saveSignToLibrary">{{ signEditingId ? "更新这条" : "存入签名库" }}</button>
        <button v-if="signEditingId" type="button" @click="forkSign">另存为新的</button>
        <div class="sign-lib">
          <div v-for="item in signLibrary" :key="item.id" class="sign-chip" :class="{ on: item.id === signEditingId }">
            <button type="button" class="pick" :title="item.name" @click="useSign(item)">
              <img v-if="item.kind === 'png' && item.image" :src="item.image" alt="" />
              <span :style="item.kind === 'text' ? { fontFamily: item.font, color: item.color } : undefined">{{ item.name }}</span>
            </button>
            <button type="button" class="x" title="从签名库去掉" @click="removeSign(item.id)">×</button>
          </div>
          <span v-if="!signLibrary.length" class="sign-empty">签名库还是空的。写好字或放进 PNG，点存入签名库，下次从这里拿。</span>
        </div>
        <span v-if="latinOnChinese" class="hint">现在写的是汉字，英文签名体里没有这些字，换来换去都会是同一种中文。打开字体，用「中文艺术」里的预览选一款。</span>
        <span class="hint">点字体后，每一行都用你正在写的字展示这款字体。中文艺术字能直接写汉字。英文签名体只含拉丁字母，写中文时不会变。在图上按住拖动改位置，滚轮改大小。也可以再上传 ttf、otf。摸鱼模式打开时，大图和缩略图要点一下才显示。再点签名会按原图重画，不会叠两层。</span>
      </div>
      <div v-if="store.tab === 'mosaic'" class="censor">
        <span>部位</span>
        <label v-for="part in partOptions" :key="part.id" class="chk">
          <input v-model="censorParts" type="checkbox" :value="part.id" />{{ part.label }}
        </label>
        <span>模型</span>
        <template v-for="engine in censorEngines.filter((item) => item.kind !== 'face')" :key="engine.id">
          <label class="chk" :class="{ miss: !engine.present }">
            <input v-if="enginePref[engine.id]" v-model="enginePref[engine.id].on" type="checkbox" />{{ engine.title }}
          </label>
          <input v-if="enginePref[engine.id]" v-model.number="enginePref[engine.id].conf" type="number" min="0.05" max="0.95" step="0.05" title="置信度" />
          <button v-if="engine.builtin && !engine.present" type="button" :disabled="busy" @click="downloadCensor(engine.id)">下载</button>
        </template>
        <button v-if="!censorEngines.length" type="button" @click="refreshCensor">刷新模型</button>
        <label class="chk"><input v-model="censorPrecise" type="checkbox" />精确</label>
        <label class="chk"><input v-model="censorFace" type="checkbox" />面部保护</label>
        <label class="chk"><input v-model="censorFaceMale" type="checkbox" />男性也保护</label>
        <button v-if="!faceReady" type="button" :disabled="busy" @click="downloadCensor('anime_face')">下载面部模型</button>
        <label>形状
          <select v-model="censorShape">
            <option value="fit">贴合</option>
            <option value="ellipse">椭圆</option>
            <option value="rect">方框</option>
          </select>
        </label>
        <label>方式
          <select v-model="censorMode">
            <option value="mosaic">马赛克</option>
            <option value="blur">模糊</option>
          </select>
        </label>
        <label>膨胀 <input v-model.number="censorDilate" type="number" min="0" max="80" /></label>
        <label>马赛克颗粒 <input v-model.number="censorMosaicBlock" type="number" min="2" max="80" /> 像素</label>
        <label>模糊程度 <input v-model.number="censorBlurRadius" type="number" min="1" max="80" /></label>
        <button type="button" @click="resetCensorDefaults">恢复默认</button>
        <button type="button" @click="openCensorDir">模型目录</button>
        <button type="button" @click="refreshCensor">刷新</button>
        <span class="hint">颗粒越大马赛克越粗，模糊程度越大越糊。改完后新涂的笔刷马上按这个数值，已经打过的图要点打码全部才会重打。贴合时分割模型按轮廓，框模型按颜色贴着物体，再按膨胀像素向外扩。</span>
      </div>
      <div v-if="store.tab === 'mosaic' && reviewOn" class="review-bar">
        <button type="button" :disabled="metaActive <= 0" @click="stepReview(-1)">上一张</button>
        <span>{{ metaActive + 1 }} / {{ extra.length }}</span>
        <button type="button" :disabled="metaActive >= extra.length - 1" @click="stepReview(1)">下一张</button>
        <button type="button" class="tool" :class="{ on: brushMode === 'add' }" title="画笔 B" @click="brushMode = 'add'">
          <NaiIcon name="brush" :size="16" />
        </button>
        <button type="button" class="tool" :class="{ on: brushMode === 'erase' }" title="橡皮 E" @click="brushMode = 'erase'">
          <NaiIcon name="eraser" :size="16" />
        </button>
        <button type="button" class="tool" :class="{ on: brushShape === 'round' }" title="圆形笔刷" @click="brushShape = 'round'">
          <i class="shape round" />
        </button>
        <button type="button" class="tool" :class="{ on: brushShape === 'square' }" title="方形笔刷" @click="brushShape = 'square'">
          <i class="shape square" />
        </button>
        <span>笔刷 {{ brushRadius }}</span>
        <input v-model.number="brushRadius" type="range" min="4" max="180" />
        <span>{{ censorMode === "blur" ? `模糊 ${reviewBlock}` : `颗粒 ${reviewBlock} 像素` }}</span>
        <span>{{ Math.round(reviewZoom * 100) }}%</span>
        <button type="button" @click="undoReview">撤销</button>
        <button type="button" class="primary" @click="saveReviewed">保存到目录</button>
      </div>
      <div class="stage" :class="{ single: store.tab !== 'restore' }">
        <article class="pane">
          <b>{{ previewTitle }}</b>
          <div class="view" @click="onQueueViewClick" @wheel.prevent="onReviewWheel" @contextmenu.prevent>
            <canvas
              v-show="reviewOn && store.tab === 'mosaic'"
              ref="reviewCanvas"
              class="review-canvas"
              @pointerdown="onBrushDown"
              @pointermove="onBrushMove"
              @pointerup="onBrushUp"
              @pointercancel="onBrushUp"
              @pointerleave="brushCursor.show = false"
            />
            <canvas
              v-show="store.tab === 'sign' && previewFile && !queueHeld(previewFile.id, 'view')"
              ref="signCanvas"
              class="sign-canvas"
              @pointerdown="onSignDown"
              @pointermove="onSignMove"
              @pointerup="onSignUp"
              @pointercancel="onSignUp"
            />
            <img v-if="previewFile && !(reviewOn && store.tab === 'mosaic') && store.tab !== 'sign' && !queueHeld(previewFile.id, 'view')" :src="previewFile.dataUrl" alt="" />
            <p v-else-if="queueHeld(previewFile?.id, 'view')">显示</p>
            <p v-else-if="!(reviewOn && store.tab === 'mosaic') && !(store.tab === 'sign' && previewFile)">{{ previewEmpty }}</p>
          </div>
        </article>
        <article v-if="store.tab === 'restore' && extra.length > 1" class="pane">
          <b>还原后</b>
          <div class="view">
            <img :src="extra[extra.length - 1].dataUrl" alt="" />
      </div>
        </article>
      </div>
      <p v-if="isImageQueue(store.tab) && extra.length" class="path">单击选中当前图，按住 Ctrl 加选，按住 Shift 连选。拖已选的缩略图一起调整顺序。{{ store.tab === "mosaic" ? "没有需要打码的图片也会按这个顺序保存。" : store.tab === "noise" ? `添加杂色和保存按这个顺序命名，例如 ${numberedName(0, extra.length)}.png。` : store.tab === "sign" ? `签名和保存按这个顺序命名，例如 ${numberedName(0, extra.length)}.png。` : `清除和保存按这个顺序命名，例如 ${numberedName(0, extra.length)}.png。` }}</p>
      <div v-if="isImageQueue(store.tab) ? extra.length : extra.length > 1" ref="metaQueue" class="queue" :class="{ sorting: dragFrom >= 0 }">
        <button
          v-for="(file, i) in extra"
          :key="file.id"
          type="button"
          class="shot"
          :class="{ on: queueCanSort() ? (metaPicked.length ? metaPicked.includes(file.id) : i === metaActive) : i === 0, over: queueCanSort() && metaSorting && dragOver === i, dragging: queueCanSort() && metaSorting && metaPicked.includes(file.id) }"
          @click="queueCanSort() ? undefined : focusExtra(i)"
          @pointerdown="queueCanSort() && onMetaPointerDown(i, $event)"
          @pointermove="queueCanSort() && onMetaPointerMove($event)"
          @pointerup="queueCanSort() && onMetaPointerUp($event)"
          @pointercancel="queueCanSort() && onMetaPointerUp($event)"
        >
          <img v-if="!queueHeld(file.id, 'shot')" :src="file.dataUrl" alt="" draggable="false" />
          <span v-else class="hold">显示</span>
          <i>{{ queueCanSort() ? numberedName(i, extra.length) : i + 1 }}</i>
        </button>
      </div>
      <p v-if="previewFile" class="path">{{ previewPathLabel }}</p>
    </template>
    <div
      v-if="brushCursor.show && reviewOn"
      class="brush-ring"
      :class="{ square: !brushCursor.round }"
      :style="{ left: `${brushCursor.x}px`, top: `${brushCursor.y}px`, width: `${brushCursor.d}px`, height: `${brushCursor.d}px` }"
    />
  </div>
  <Teleport to="body">
    <div
      v-if="webpMenu"
      class="webp-ctx"
      :style="{ left: `${webpMenu.x}px`, top: `${webpMenu.y}px` }"
      @pointerdown.stop
      @contextmenu.prevent
    >
      <button type="button" @click="copyFromWebpMenu">复制图片</button>
    </div>
  </Teleport>
</template>

<style scoped>
.webp-stage { grid-template-columns: minmax(220px, 340px) minmax(0, 1fr); }
.webp-ctx {
  position: fixed;
  z-index: 40;
  min-width: 148px;
  padding: 6px;
  border-radius: 10px;
  background: #1c2038;
  border: 1px solid rgba(255,255,255,.14);
  box-shadow: 0 12px 32px rgba(0,0,0,.45);
}
.webp-ctx button {
  display: block;
  width: 100%;
  margin: 0;
  padding: 8px 10px;
  border: 0;
  border-radius: 8px;
  background: transparent;
  color: #fff;
  text-align: left;
}
.webp-ctx button:hover { background: rgba(255,255,255,.1); }
.toolbar input[type="range"] { width: 108px; margin-left: 8px; accent-color: var(--heading); vertical-align: middle; }
.webp-dir { width: min(320px, 32vw); }
.webp-log {
  flex: none;
  height: 72px;
  margin: 0 12px 12px;
  overflow: auto;
  padding: 8px 10px;
  border-radius: 8px;
  background: var(--bg1);
  color: rgba(255,255,255,.62);
  font: 12px/1.5 ui-monospace, Consolas, monospace;
  white-space: pre-wrap;
}
.page {
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--bg0);
}
.tabs, .toolbar, .queue-bar, .queue {
  display: flex;
  align-items: center;
  gap: 8px;
  flex: none;
}
.tabs { padding: 10px 12px 0; }
.toolbar, .queue-bar { padding: 8px 12px; }
.toolbar { flex-wrap: wrap; overflow: hidden; }
.queue-bar { overflow: hidden; flex-wrap: nowrap; }
.toolbar > *, .queue-bar > * { flex: none; white-space: nowrap; }
.toolbar > .swallow { flex: 1 1 280px; white-space: normal; }
.swallow {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  max-width: 460px;
  background: transparent;
  padding: 0 4px;
  font-size: 12px;
  line-height: 1.35;
  text-align: left;
}
.swallow input { margin-top: 2px; accent-color: #7aa2ff; }
.swallow b { display: block; font-weight: 600; }
.swallow small { display: block; color: #b7b9d6; }
.save-dir {
  max-width: 180px;
  overflow: hidden;
  text-overflow: ellipsis;
  color: #f5f3c2;
  font-size: 12px;
}
button, .file, label {
  border: 0;
  border-radius: 8px;
  background: #2e3152;
  color: var(--heading);
  padding: 8px 10px;
}
button.on { background: #3d4270; color: #fff; }
.file { position: relative; overflow: hidden; }
.file input { position: absolute; inset: 0; opacity: 0; cursor: pointer; }
input[type="text"], input:not([type]), .grow, .name {
  background: #16182d;
  border: 0;
  border-radius: 8px;
  color: #fff;
  padding: 8px 10px;
}
.grow { width: 180px; }
.name { width: 160px; }
.color input, label input[type="number"] {
  margin-left: 6px;
  background: #16182d;
  border: 0;
  color: #fff;
  border-radius: 6px;
  width: 72px;
  padding: 4px 6px;
}
.color input { width: 36px; height: 24px; padding: 0; }
.primary { background: #f5f3c2; color: #0e0f21; font-weight: 700; }
.spacer { flex: 1 1 12px; min-width: 0; }
.stage {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
  padding: 0 12px;
}
.stage.single { grid-template-columns: 1fr; }
.pane {
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--bg1);
  border-radius: 12px;
  overflow: hidden;
}
.pane b {
  flex: none;
  padding: 8px 12px 0;
  color: rgba(255,255,255,0.55);
  font-size: 12px;
  font-weight: 600;
}
.view {
  flex: 1;
  min-height: 0;
  min-width: 0;
  position: relative;
  overflow: hidden;
}
.review-bar {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 12px 8px;
  overflow-x: auto;
  color: rgba(255,255,255,0.72);
  font-size: 12px;
}
.review-bar > * { flex: none; white-space: nowrap; }
.review-bar input[type="range"] { width: 120px; accent-color: var(--heading); }
.review-bar .tool { display: grid; place-items: center; width: 34px; height: 34px; padding: 0; }
.review-bar .shape { display: block; border: 2px solid currentColor; }
.review-bar .shape.round { width: 14px; height: 14px; border-radius: 50%; }
.review-bar .shape.square { width: 12px; height: 12px; }
.review-canvas {
  position: absolute;
  left: 50%;
  top: 50%;
  z-index: 2;
  transform: translate(-50%, -50%);
  cursor: none;
  touch-action: none;
}
.brush-ring {
  position: fixed;
  border: 1.5px solid #fff;
  border-radius: 50%;
  pointer-events: none;
  transform: translate(-50%, -50%);
  box-shadow: 0 0 0 1px rgba(0,0,0,0.85);
  z-index: 30;
}
.brush-ring.square { border-radius: 2px; }
.view img {
  position: absolute;
  left: 8px;
  top: 8px;
  width: calc(100% - 16px);
  height: calc(100% - 16px);
  object-fit: contain;
  object-position: center;
  -webkit-user-drag: none;
  user-select: none;
}
.view p {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  padding: 16px;
  pointer-events: none;
  z-index: 1;
}
.view p, .empty, .path {
  margin: 0;
  color: rgba(255,255,255,0.45);
  font-size: 13px;
  text-align: center;
}
.queue-bar { color: rgba(255,255,255,0.55); font-size: 12px; }
.queue-bar em {
  font-style: normal;
  max-width: 42vw;
  overflow: hidden;
  text-overflow: ellipsis;
}
.queue {
  height: 112px;
  padding: 0 12px 12px;
  overflow-x: auto;
  overflow-y: hidden;
}
.shot {
  width: 84px;
  height: 96px;
  padding: 0;
  position: relative;
  overflow: hidden;
  background: #16182d;
  border-radius: 8px;
  cursor: pointer;
  flex: none;
}
.shot.on { outline: 2px solid var(--heading); }
.shot.over { outline: 2px dashed #f5f3c2; }
.shot.dragging { opacity: 0.45; }
.queue.sorting { cursor: grabbing; }
.queue.sorting .shot { cursor: grabbing; touch-action: none; }
.shot.done { outline-color: var(--ok); }
.shot.error { outline-color: var(--danger); }
.shot img { width: 100%; height: 100%; object-fit: cover; }
.shot .hold {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  color: rgba(255,255,255,.72);
  font-size: 12px;
  background: #16182d;
}
.shot i {
  position: absolute;
  left: 4px;
  top: 4px;
  font-style: normal;
  font-size: 11px;
  background: rgba(0,0,0,0.55);
  color: #fff;
  border-radius: 99px;
  padding: 1px 6px;
}
.shot.static { display: flex; flex-direction: column; }
.shot.static img { height: 68px; }
.shot.static span { display: flex; }
.shot.static button { flex: 1; border-radius: 0; padding: 2px 0; font-size: 11px; }
.path { padding: 0 12px 10px; text-align: left; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.censor {
  flex: none;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 8px;
  padding: 0 12px 8px;
  color: rgba(255,255,255,0.72);
  font-size: 12px;
}
.censor .chk { background: transparent; padding: 2px 4px; }
.censor .miss { color: #e8b4b4; }
.censor .hint { flex-basis: 100%; color: rgba(255,255,255,0.45); }
.censor select {
  margin-left: 6px;
  background: #16182d;
  color: #fff;
  border: 0;
  border-radius: 6px;
  padding: 4px 6px;
}
.sign-canvas {
  position: absolute;
  left: 8px;
  top: 8px;
  z-index: 2;
  touch-action: none;
  cursor: grab;
  user-select: none;
}
.sign-canvas:active { cursor: grabbing; }
.sign-text { width: 180px; }
.font-pick { position: relative; }
.font-current {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 1px;
  min-width: 148px;
  max-width: 240px;
  padding: 4px 10px 5px;
  background: #16182d;
  border-radius: 8px;
  color: #fff;
  text-align: left;
}
.font-current strong {
  max-width: 220px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 20px;
  font-weight: 400;
  line-height: 1.15;
}
.font-current small,
.font-menu small {
  color: rgba(255,255,255,0.45);
  font-size: 11px;
  line-height: 1.2;
}
.font-menu {
  position: fixed;
  z-index: 50;
  max-height: min(420px, calc(100vh - 24px));
  overflow: auto;
  padding: 8px;
  background: #191b31;
  border: 1px solid #2c3054;
  border-radius: 10px;
  box-shadow: 0 16px 40px rgba(0, 0, 0, 0.45);
}
.font-menu section { display: grid; gap: 2px; margin-bottom: 8px; }
.font-menu b {
  padding: 4px 8px 2px;
  color: #f5f3c2;
  font-size: 11px;
  font-weight: 600;
}
.font-menu button {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 12px;
  width: 100%;
  padding: 6px 8px;
  background: transparent;
  color: #fff;
  text-align: left;
  border-radius: 6px;
}
.font-menu button:hover,
.font-menu button.on { background: #242848; }
.font-menu em {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-style: normal;
  font-size: 24px;
  line-height: 1.2;
}
.font-menu small { flex: none; }
.sign-bar input[type="range"] { width: 110px; margin-left: 6px; accent-color: var(--heading); }
.sign-lib {
  flex: 1 0 100%;
  display: flex;
  gap: 8px;
  overflow-x: auto;
  padding-top: 2px;
}
.sign-chip {
  position: relative;
  flex: none;
  display: flex;
  align-items: center;
  max-width: 190px;
  height: 36px;
  padding-right: 18px;
  border-radius: 8px;
  background: #16182d;
}
.sign-chip.on { outline: 2px solid var(--heading); }
.sign-chip .pick {
  display: flex;
  align-items: center;
  gap: 6px;
  max-width: 160px;
  height: 36px;
  padding: 0 8px;
  background: transparent;
  overflow: hidden;
}
.sign-chip .pick span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.sign-chip img { width: 26px; height: 26px; object-fit: contain; flex: none; }
.sign-chip .x {
  position: absolute;
  right: 0;
  top: 0;
  width: 18px;
  height: 36px;
  padding: 0;
  background: transparent;
  color: rgba(255,255,255,0.72);
}
.sign-empty { color: rgba(255,255,255,0.45); font-size: 12px; padding: 8px 0; }
</style>

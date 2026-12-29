import { invoke } from "@tauri-apps/api/core";
import type {
  AccountSummary,
  AppSettings,
  CharCaption,
  GenerateParams,
  GenerateResult,
  HistoryGroup,
  HistoryItem,
  MetadataReport,
  PreciseReference,
  SessionRecord,
  TokenStatus,
  VibeImage,
} from "@/types/nai";

export type GenerateApiRequest = GenerateParams & {
  imageBase64?: string;
  strength?: number;
  noise?: number;
  maskBase64?: string;
  charCaptions?: CharCaption[];
  vibeImages?: Array<Pick<VibeImage, "base64" | "infoExtracted" | "strength">>;
  preciseReferences?: Array<Pick<PreciseReference, "base64" | "type" | "strength" | "fidelity">>;
  normalizeVibe?: boolean;
  resultCrop?: { x: number; y: number; width: number; height: number };
};

export function settingsGet() {
  return invoke<AppSettings>("settings_get");
}

export function batchLibraryLoad() {
  return invoke<unknown>("batch_library_load");
}

export function batchLibrarySave(library: unknown) {
  return invoke<void>("batch_library_save", { library });
}

export function settingsSave(settings: AppSettings) {
  return invoke<AppSettings>("settings_save", { settings });
}

export function historyList() {
  return invoke<HistoryItem[]>("history_list");
}

export function historyReorder(ids: string[]) {
  return invoke<void>("history_reorder", { ids });
}

export interface HistoryFolderImport {
  imported: number;
  skipped: number;
  already: number;
  scanned: number;
  cancelled: boolean;
}

export function historyImportFolder(groupId = "") {
  return invoke<HistoryFolderImport>("history_import_folder", { groupId, group_id: groupId });
}

export function historyDelete(id: string) {
  return invoke<void>("history_delete", { id });
}

export function historyGroupsList() {
  return invoke<HistoryGroup[]>("history_groups_list");
}

export function historyGroupCreate(name: string) {
  return invoke<HistoryGroup>("history_group_create", { name });
}

export function historyGroupRename(id: string, name: string) {
  return invoke<HistoryGroup>("history_group_rename", { id, name });
}

export function historyGroupDelete(id: string) {
  return invoke<void>("history_group_delete", { id });
}

export function historySetGroup(id: string, groupId: string) {
  return invoke<HistoryItem>("history_set_group", { id, groupId, group_id: groupId });
}

export function historyArrangeGroups() {
  return invoke<{ moved: number; missing: number; failed: number }>("history_arrange_groups");
}

export function revealInFolder(path: string) {
  return invoke<void>("reveal_in_folder", { path });
}

export function accountGet() {
  return invoke<AccountSummary>("account_get");
}

export function accountRefresh() {
  return invoke<AccountSummary>("account_refresh");
}

export function pickOutputDir() {
  return invoke<string | null>("pick_output_dir");
}

export function openOutputDir() {
  return invoke<void>("open_output_dir");
}

export function readImageDataUrl(path: string) {
  return invoke<string>("read_image_data_url", { path });
}

export interface DlssStatus {
  installed: boolean;
  windows: boolean;
  tag: string;
  message: string;
}

export interface DlssEnhanceRequest {
  sourcePath: string;
  scale: number;
  style: number;
  intensity: number;
  localStructure: number;
  localTone: number;
  detail: number;
  color: number;
  skin: number;
  autoMask: boolean;
  prompt?: string;
  negativePrompt?: string;
  seed?: number;
  model?: string;
  groupId?: string;
}

export function dlssnrStatus() {
  return invoke<DlssStatus>("dlssnr_status");
}

export function dlssnrInstall() {
  return invoke<DlssStatus>("dlssnr_install");
}

export function dlssnrEnhance(request: DlssEnhanceRequest) {
  return invoke<HistoryItem>("dlssnr_enhance", { request });
}

export function librarySaveImage(id: string, dataUrl: string) {
  return invoke<string>("library_save_image", { id, dataUrl });
}

export function libraryDeleteImage(path: string) {
  return invoke<void>("library_delete_image", { path });
}

export function fetchRemoteImage(url: string) {
  return invoke<string>("fetch_remote_image", { url });
}

export function translateText(text: string, langpair = "zh-CN|en") {
  return invoke<string>("translate_text", { text, langpair });
}

export function tokenVerify(token: string) {
  return invoke<TokenStatus>("token_verify", { token });
}

export function generateTxt2img(request: GenerateApiRequest) {
  return invoke<GenerateResult>("generate_txt2img", { request });
}

export function generateImg2img(request: GenerateApiRequest & { imageBase64: string; strength: number }) {
  return invoke<GenerateResult>("generate_img2img", { request });
}

export function upscaleImage(request: { imageBase64: string; scale?: number }) {
  return invoke<GenerateResult>("upscale_image", { request });
}

export function augmentImage(request: { imageBase64: string; tool: string; width?: number; height?: number; prompt?: string }) {
  return invoke<GenerateResult>("augment_image", { request });
}

export function sessionsList() {
  return invoke<SessionRecord[]>("sessions_list");
}

export function sessionUpsert(payload: {
  id?: string;
  params: GenerateParams;
  characters: CharCaption[];
  i2iStrength: number;
  batchCount: number;
  imageIds: string[];
  imagePaths: string[];
  thumbnailPath?: string;
}) {
  return invoke<SessionRecord>("session_upsert", { payload });
}

export function sessionLoad(id: string) {
  return invoke<SessionRecord>("session_load", { id });
}

export function sessionDelete(id: string) {
  return invoke<void>("session_delete", { id });
}

export function sessionNew() {
  return invoke<string>("session_new");
}

export interface WorkspacePrecise {
  id: string;
  previewUrl: string;
  type: string;
  strength: number;
  fidelity: number;
  enabled: boolean;
}

export interface WorkspaceVibe {
  id: string;
  previewUrl: string;
  infoExtracted: number;
  strength: number;
  enabled: boolean;
  name?: string;
}

export interface WorkspaceSnapshot {
  params: GenerateParams;
  characters: CharCaption[];
  currentSessionId: string;
  i2iStrength: number;
  i2iNoise: number;
  batchCount: number;
  normalizeVibe: boolean;
  positionCustom: boolean;
  i2iImage: string;
  i2iUnchanged?: boolean;
  preciseReferences: WorkspacePrecise[];
  vibeImages: WorkspaceVibe[];
}

export function workspaceSave(payload: WorkspaceSnapshot) {
  return invoke<void>("workspace_save", { payload });
}

export function workspaceLoad() {
  return invoke<WorkspaceSnapshot | null>("workspace_load");
}

export function inspectImage(path: string) {
  return invoke<MetadataReport>("inspect_image", { path });
}

export function inspectImageBytes(base64Data: string) {
  return invoke<MetadataReport>("inspect_image_bytes", { base64Data, base64_data: base64Data });
}

export interface TagSuggestion {
  tag: string;
  count: number;
  category: number;
  description: string;
}

export function danbooruStatus() {
  return invoke<{ downloaded: boolean; count: number }>("danbooru_status");
}

export function downloadDanbooru() {
  return invoke<{ downloaded: boolean; count: number }>("download_danbooru");
}

export function suggestTags(query: string, limit = 8) {
  return invoke<TagSuggestion[]>("suggest_tags", { query, limit });
}

export interface SemanticTag {
  tag: string;
  cnName: string;
  category: string;
  count: number;
  wiki: string;
}

export function danbooruSemanticSearch(query: {
  query: string;
  searchMode?: string;
  category?: string;
  showNsfw?: boolean;
}) {
  return invoke<SemanticTag[]>("danbooru_semantic_search", { query });
}

export interface TagLookup {
  tag: string;
  found: boolean;
  count: number;
  category: number;
  description: string;
}

export function lookupTags(names: string[]) {
  return invoke<TagLookup[]>("lookup_tags", { names });
}

export function danbooruBrowse(query: string, limit = 80) {
  return invoke<TagSuggestion[]>("danbooru_browse", { query, limit });
}

export function danbooruOnlineTags(query: string, limit = 40) {
  return invoke<TagSuggestion[]>("danbooru_online_tags", { query, limit });
}

export function danbooruRelatedTags(name: string) {
  return invoke<TagSuggestion[]>("danbooru_related_tags", { name });
}

export interface TagWiki {
  tag: string;
  found: boolean;
  title: string;
  body: string;
  otherNames: string[];
}

export function danbooruWiki(name: string) {
  return invoke<TagWiki>("danbooru_wiki", { name });
}

export function addCustomTag(name: string, cn: string, category = 0) {
  return invoke<TagLookup>("add_custom_tag", { name, cn, category });
}

export function translateTagIntoLibrary(name: string) {
  return invoke<TagLookup>("translate_tag_into_library", { name });
}

export interface WdLabel {
  label: string;
  confidence: number;
}

export interface WdGroup {
  label?: string;
  confidences: WdLabel[];
}

export interface WdTagResult {
  prompt: string;
  rating: WdGroup;
  characters: WdGroup;
  tags: WdGroup;
}

export function wdTagImage(request: {
  imageBase64: string;
  model?: string;
  generalThresh?: number;
  generalMcut?: boolean;
  characterThresh?: number;
  characterMcut?: boolean;
  jobId?: string;
  hfToken?: string;
}) {
  return invoke<WdTagResult>("wd_tag_image", { request });
}

export function wdTagCancel(jobId?: string) {
  return invoke<void>("wd_tag_cancel", { jobId: jobId ?? null, job_id: jobId ?? null });
}

export interface GpuInfo {
  name: string;
  vramMb: number;
  driver: string;
}

export interface GpuDetectResult {
  usable: boolean;
  reason: string;
  gpus: GpuInfo[];
}

export interface ClTaggerStatus {
  enabled: boolean;
  downloaded: boolean;
  version: string;
  dir: string;
  missing: string[];
}

export function gpuDetect() {
  return invoke<GpuDetectResult>("gpu_detect");
}

export function clTaggerStatus() {
  return invoke<ClTaggerStatus>("cl_tagger_status");
}

export function clTaggerDownload(token?: string) {
  return invoke<ClTaggerStatus>("cl_tagger_download", { token: token?.trim() || null });
}

export function clTaggerOpenDir() {
  return invoke<void>("cl_tagger_open_dir");
}

export interface ReverseTag {
  id: string;
  label: string;
  confidence: number;
  kind: "character" | "general" | string;
  found: boolean | null;
  description: string;
  category: number;
}

export interface ReverseRating {
  label: string;
  confidence: number;
}

export interface ReverseJob {
  id: string;
  name: string;
  image: string;
  thumb?: string;
  path?: string;
  status: "idle" | "running" | "done" | "error" | "cancelled" | string;
  progress: number;
  progressMsg: string;
  error: string;
  tags: ReverseTag[];
  rating: ReverseRating[];
}

export interface ReverseTaskSummary {
  id: string;
  savedAt: string;
  name: string;
  imageCount: number;
  doneCount: number;
  thumbnailPath: string;
  model: string;
}

export interface ReverseTask {
  id: string;
  savedAt: string;
  name: string;
  model: string;
  generalThresh: number;
  generalMcut: boolean;
  characterThresh: number;
  characterMcut: boolean;
  jobs: ReverseJob[];
}

export function reverseTasksList() {
  return invoke<ReverseTaskSummary[]>("reverse_tasks_list");
}

export function reverseTaskCurrent() {
  return invoke<string | null>("reverse_task_current");
}

export function reverseTaskSave(payload: {
  id?: string;
  sourceTaskId?: string;
  name?: string;
  model: string;
  generalThresh: number;
  generalMcut: boolean;
  characterThresh: number;
  characterMcut: boolean;
  jobs: ReverseJob[];
}) {
  return invoke<ReverseTaskSummary>("reverse_task_save", { payload });
}

export function reverseTaskLoad(id: string) {
  return invoke<ReverseTask>("reverse_task_load", { id });
}

export function reverseTaskDelete(id: string) {
  return invoke<void>("reverse_task_delete", { id });
}

export function reverseTaskNew() {
  return invoke<void>("reverse_task_new");
}

export function reverseJobImage(taskId: string, jobId: string) {
  return invoke<string>("reverse_job_image", { taskId, jobId });
}

export interface QuickCollection {
  id: string;
  title: string;
  author: string;
  version: string;
  type: string;
  entryCount: number;
  imagedCount: number;
  nsfw: boolean;
  cover: string;
  coverUrl: string;
}

export interface QuickCategory {
  path: string[];
  count: number;
}

export interface QuickChar {
  label: string;
  prompt: string;
  negative?: string;
}

export interface QuickImage {
  previewUrl: string;
  originalUrl: string;
  width: number;
  height: number;
}

export interface QuickEntry {
  id: string;
  collectionId: string;
  title: string;
  path: string[];
  prompt: string;
  negative: string;
  note: string;
  nsfw: boolean;
  characterPrompts: QuickChar[];
  images: QuickImage[];
  coverUrl: string;
  sourceUrl: string;
  model: string;
  sampler: string;
  steps: number | null;
  seed: number | null;
  width: number | null;
  height: number | null;
  cfgScale: number | null;
}

export interface QuickPage {
  release: string;
  collectionId: string;
  collectionTitle: string;
  page: number;
  pageSize: number;
  total: number;
  categories: QuickCategory[];
  items: QuickEntry[];
}

export function quicktagCatalog(safeOnly = true) {
  return invoke<{ release: string; collections: QuickCollection[] }>("quicktag_catalog", { safeOnly, safe_only: safeOnly });
}

export function quicktagSearch(payload: {
  collectionId: string;
  query?: string;
  path?: string[];
  page?: number;
  pageSize?: number;
  safeOnly?: boolean;
}) {
  return invoke<QuickPage>("quicktag_search", {
    collectionId: payload.collectionId,
    collection_id: payload.collectionId,
    query: payload.query ?? "",
    path: payload.path ?? [],
    page: payload.page ?? 1,
    pageSize: payload.pageSize ?? 48,
    page_size: payload.pageSize ?? 48,
    safeOnly: payload.safeOnly ?? true,
    safe_only: payload.safeOnly ?? true,
  });
}

export function quicktagEntry(collectionId: string, entryId: string) {
  return invoke<QuickEntry>("quicktag_entry", { collectionId, collection_id: collectionId, entryId, entry_id: entryId });
}

export interface ReferencePreset {
  id: string;
  name: string;
  group: string;
  createdAt: string;
  sourceId?: string;
  vibeImages: Array<{
    previewUrl: string;
    base64: string;
    infoExtracted: number;
    strength: number;
    enabled: boolean;
    name?: string;
  }>;
  preciseReferences: Array<{
    previewUrl: string;
    base64: string;
    type: string;
    strength: number;
    fidelity: number;
    enabled: boolean;
  }>;
  normalizeVibe: boolean;
}

export function referencePresetList() {
  return invoke<ReferencePreset[]>("reference_preset_list");
}

export function referencePresetSave(preset: ReferencePreset) {
  return invoke<ReferencePreset>("reference_preset_save", { preset });
}

export function referencePresetDelete(id: string) {
  return invoke<void>("reference_preset_delete", { id });
}

export interface CatalogGame {
  id: string;
  name: string;
  categories: string[];
}

export interface CatalogAsset {
  id: string;
  game: string;
  category: string;
  name: string;
  search: string;
  width: number;
  height: number;
  bytes: number;
  thumbnailUrl: string;
  downloadUrls: string[];
}

export interface CatalogManifest {
  generatedAt: string;
  provider: string;
  games: CatalogGame[];
  assets: CatalogAsset[];
}

export function referenceCatalogLoad(refresh = false) {
  return invoke<CatalogManifest>("reference_catalog_load", { refresh });
}

export function referenceCatalogDownload(urls: string[]) {
  return invoke<string>("reference_catalog_download", { urls });
}

export interface SavedImage {
  path: string;
  dataUrl: string;
}

export function apngDisguise(payload: { cover: string; reals: string[]; delayMs?: number; padColor?: string; name?: string; serial?: string }) {
  return invoke<SavedImage>("apng_disguise", {
    cover: payload.cover,
    reals: payload.reals,
    delayMs: payload.delayMs,
    delay_ms: payload.delayMs,
    padColor: payload.padColor,
    pad_color: payload.padColor,
    name: payload.name,
    serial: payload.serial,
  });
}

export function apngClean(image: string) {
  return invoke<string>("apng_clean", { image });
}

export function copyImageFiles(paths: string[]) {
  return invoke<void>("copy_image_files", { paths });
}

export function apngCoverWebp(payload: { cover: string; real: string; delayMs?: number; quality?: number; padColor?: string; name?: string; outDir?: string }) {
  return invoke<SavedImage>("apng_cover_webp", {
    cover: payload.cover,
    real: payload.real,
    delayMs: payload.delayMs,
    delay_ms: payload.delayMs,
    quality: payload.quality,
    padColor: payload.padColor,
    pad_color: payload.padColor,
    name: payload.name,
    outDir: payload.outDir,
    out_dir: payload.outDir,
  });
}

export function apngOpenDir(dir: string) {
  return invoke<void>("apng_open_dir", { dir });
}

export function apngGif(payload: { frames: string[]; delayMs?: number; padColor?: string; fitFirst?: boolean; serial?: string }) {
  return invoke<SavedImage>("apng_gif", {
    frames: payload.frames,
    delayMs: payload.delayMs,
    delay_ms: payload.delayMs,
    padColor: payload.padColor,
    pad_color: payload.padColor,
    fitFirst: payload.fitFirst,
    fit_first: payload.fitFirst,
    serial: payload.serial,
  });
}

export function apngStrip(image: string, name = "") {
  return invoke<SavedImage>("apng_strip", { image, name });
}

export function copyNumberedImages(items: { path: string; sourcePath: string; name?: string }[], destDir: string) {
  return invoke<{ moved: number; skipped: number; paths: string[] }>("copy_numbered_images", {
    items,
    destDir,
    dest_dir: destDir,
  });
}

export function fileCleanedImages(items: { path: string; sourcePath: string; name?: string }[], destDir: string) {
  return invoke<{ moved: number; skipped: number; paths: string[] }>("file_cleaned_images", {
    items,
    destDir,
    dest_dir: destDir,
  });
}

export function apngMosaic(image: string, block = 16) {
  return invoke<SavedImage>("apng_mosaic", { image, block });
}

export function apngGrain(payload: { image: string; amount?: number; size?: number; color?: boolean; name?: string }) {
  return invoke<SavedImage>("apng_grain", {
    image: payload.image,
    amount: payload.amount,
    size: payload.size,
    color: payload.color,
    name: payload.name,
  });
}

export interface CensorEngineInfo {
  id: string;
  title: string;
  present: boolean;
  kind: string;
  defaultConf: number;
  builtin: boolean;
  file: string;
}

export interface CensorStatus {
  dir: string;
  faceReady: boolean;
  engines: CensorEngineInfo[];
}

export interface CensorResult {
  path: string;
  dataUrl: string;
  hits: number;
  block: number;
  note: string;
}

export function censorStatus() {
  return invoke<CensorStatus>("censor_status");
}

export function censorDownload(id: string) {
  return invoke<CensorStatus>("censor_download", { id });
}

export function censorOpenDir() {
  return invoke<void>("censor_open_dir");
}

export function censorSavePng(image: string) {
  return invoke<SavedImage>("censor_save_png", { image });
}

export function censorApply(request: {
  image: string;
  engines: { id: string; conf: number }[];
  parts: string[];
  precise: boolean;
  faceGuard: boolean;
  faceGuardMale: boolean;
  shape: string;
  mode: string;
  dilate: number;
  strength: number;
  minBlock: number;
}) {
  return invoke<CensorResult>("censor_apply", { request });
}

export function apngRestore(image: string) {
  return invoke<SavedImage[]>("apng_restore", { image });
}

export function pickImages() {
  return invoke<SavedImage[]>("pick_images");
}

export function pickImageFolder() {
  return invoke<SavedImage[]>("pick_image_folder");
}

export interface AppUpdateInfo {
  current: string;
  latest: string;
  notes: string;
  htmlUrl: string;
  setupUrl?: string | null;
  portableUrl?: string | null;
  available: boolean;
  portable: boolean;
}

export function appVersion() {
  return invoke<string>("app_version");
}

export function checkAppUpdate() {
  return invoke<AppUpdateInfo>("check_app_update");
}

export function openLatestRelease(url?: string) {
  return invoke<void>("open_latest_release", { url: url || "" });
}

export function installAppUpdate(info: AppUpdateInfo) {
  return invoke<void>("install_app_update", { info });
}

export interface VideoTask {
  id?: string;
  task_id?: string;
  status?: string;
  output?: { video_urls?: string[]; last_frame_url?: string | null } | null;
  error?: { code?: string; message?: string } | null;
  data?: VideoTask;
}

export function reapiVideoSubmit(body: Record<string, unknown>) {
  return invoke<VideoTask>("reapi_video_submit", { body });
}

export function reapiVideoTask(id: string) {
  return invoke<VideoTask>("reapi_video_task", { id });
}

export function reapiPublishImage(source: string) {
  return invoke<string>("reapi_publish_image", { source });
}

export function reapiSaveVideo(url: string) {
  return invoke<string>("reapi_save_video", { url });
}

export interface RuyiStatus {
  running: boolean;
  port: number;
  exePath: string;
  firefoxReady: boolean;
  firefoxCached: boolean;
  message: string;
}

export interface FingerprintAccount {
  account_id: string;
  type?: string;
  label?: string;
  status?: string;
  browser_open?: boolean;
  username?: string;
  last_error?: string;
  profile_dir?: string;
  cookie_header?: string;
  avatar_url?: string;
  updated_at?: string;
}

export function ruyiStatus() {
  return invoke<RuyiStatus>("ruyi_status");
}

export function ruyiEnsure() {
  return invoke<RuyiStatus>("ruyi_ensure");
}

export function ruyiAccounts() {
  return invoke<{ accounts?: FingerprintAccount[] }>("ruyi_accounts");
}

export function ruyiCacheFirefox() {
  return invoke<string>("ruyi_cache_firefox");
}

export function ruyiOpenBrowser(label: string, accountId = "", kind = "x") {
  return invoke<{ accountId: string }>("ruyi_open_browser", {
    label,
    accountId,
    kind,
  });
}

export interface ScriptPackageStatus {
  present: boolean;
  version: string;
  latest: string;
  updateAvailable: boolean;
  path: string;
  bytes: number;
  downloadUrl: string;
  message: string;
}

export function ruyiScriptStatus() {
  return invoke<ScriptPackageStatus>("ruyi_script_status");
}

export function ruyiScriptCheck() {
  return invoke<ScriptPackageStatus>("ruyi_script_check");
}

export function ruyiScriptDownload() {
  return invoke<ScriptPackageStatus>("ruyi_script_download");
}

export interface FirefoxBrowserStatus {
  present: boolean;
  path: string;
  bytes: number;
  message: string;
}

export function ruyiFirefoxStatus() {
  return invoke<FirefoxBrowserStatus>("ruyi_firefox_status");
}

export function ruyiFirefoxDownload() {
  return invoke<FirefoxBrowserStatus>("ruyi_firefox_download");
}

export function ruyiTwitterCreate(label: string, cookie = "", proxyName = "") {
  return invoke<TwitterCreated>("ruyi_twitter_create", { label, cookie, proxyName });
}

export function ruyiTwitterUpdate(accountId: string, label: string, cookie = "") {
  return invoke<Record<string, unknown>>("ruyi_twitter_update", { accountId, label, cookie });
}

export function ruyiTwitterDelete(accountId: string) {
  return invoke<Record<string, unknown>>("ruyi_twitter_delete", { accountId });
}

export function ruyiTwitterRefresh(accountId: string) {
  return invoke<Record<string, unknown>>("ruyi_twitter_refresh", { accountId });
}

export function ruyiTwitterOpen(accountId: string) {
  return invoke<{ proxy?: string }>("ruyi_twitter_open", { accountId });
}

export function ruyiPixivCreate(label: string, cookie = "", proxyName = "") {
  return invoke<TwitterCreated>("ruyi_pixiv_create", { label, cookie, proxyName });
}

export function ruyiPixivUpdate(accountId: string, label: string, cookie = "") {
  return invoke<Record<string, unknown>>("ruyi_pixiv_update", { accountId, label, cookie });
}

export function ruyiPixivDelete(accountId: string) {
  return invoke<Record<string, unknown>>("ruyi_pixiv_delete", { accountId });
}

export function ruyiPixivRefresh(accountId: string) {
  return invoke<Record<string, unknown>>("ruyi_pixiv_refresh", { accountId });
}

export interface PixivLike {
  id: string;
  kind: string;
  userName: string;
  userIcon: string;
  title: string;
  cover: string;
  url: string;
  at: string;
  text: string;
  count?: number;
}

export interface PixivDay {
  date: string;
  views: number;
  likes: number;
  comments: number;
  bookmarks: number;
  followers: number;
  followersTotal?: number;
}

export function ruyiPixivLikes(accountId: string, mode: "cache" | "latest" | "more" | "peek" = "latest") {
  return invoke<{ ok: boolean; items: PixivLike[]; follows: PixivLike[]; note?: string; hasMore?: boolean; unseen?: number; stale?: boolean }>("ruyi_pixiv_likes", { accountId, mode });
}

export function ruyiPixivStats(accountId: string, start: string, end: string) {
  return invoke<{ ok: boolean; days: PixivDay[]; followers: number; note: string }>("ruyi_pixiv_stats", { accountId, start, end });
}

export function ruyiPixivOpenTab(accountId: string, url: string) {
  return invoke<{ ok: boolean }>("ruyi_pixiv_open_tab", { accountId, url });
}

export function ruyiPixivOpen(accountId: string) {
  return invoke<{ proxy?: string }>("ruyi_pixiv_open", { accountId });
}

export interface ProxyChoice {
  id: string;
  name: string;
  running: boolean;
}

export interface ClashNodes {
  ok: boolean;
  message: string;
  group: string;
  current: string;
  nodes: string[];
  product: string;
  choices: ProxyChoice[];
}

export function ruyiClashNodes() {
  return invoke<ClashNodes>("ruyi_clash_nodes");
}

export function ruyiProxyProductSet(product: string) {
  return invoke<ClashNodes>("ruyi_proxy_product_set", { product });
}

export function ruyiProxyMap() {
  return invoke<Record<string, string>>("ruyi_proxy_map");
}

export function ruyiProxySet(accountId: string, proxyName: string) {
  return invoke<void>("ruyi_proxy_set", { accountId, proxyName });
}

export interface ExitIp {
  ip: string;
  via: string;
  checkUrl: string;
}

export function ruyiExitIp(accountId: string) {
  return invoke<ExitIp>("ruyi_exit_ip", { accountId });
}

export function ruyiNodeIp(proxyName: string) {
  return invoke<ExitIp>("ruyi_node_ip", { proxyName });
}

export interface TwitterCreated {
  accountId: string;
  ip: string;
  via: string;
  proxy: string;
}

export interface NurtureEvent {
  action: string;
  handle: string;
  name: string;
  text: string;
  url: string;
  at: number;
}

export interface NurtureTaskStatus {
  id: number;
  accountId: string;
  label: string;
  status: string;
  mode: string;
  minutes: number;
  likes: number;
  reposts: number;
  follows: number;
  remainingSecs: number;
  message: string;
  events: NurtureEvent[];
}

export interface NurtureStatus {
  running: boolean;
  message: string;
  tasks: NurtureTaskStatus[];
  log: string[];
}

export function ruyiNurtureStart(payload: {
  mode: "browse" | "interact" | "plaza";
  accountIds: string[];
  handles: string;
  feed: "for_you" | "following";
  rounds: number;
  likes: number;
  reposts: number;
  follows: number;
  delaySecs: number;
  minutes: number;
  parallel: number;
  headless: boolean;
}) {
  return invoke<NurtureStatus>("ruyi_nurture_start", payload);
}

export function ruyiNurtureCancel(taskId: number) {
  return invoke<NurtureStatus>("ruyi_nurture_cancel", { taskId });
}

export function ruyiNurtureStop() {
  return invoke<NurtureStatus>("ruyi_nurture_stop");
}

export function ruyiNurtureStatus() {
  return invoke<NurtureStatus>("ruyi_nurture_status");
}

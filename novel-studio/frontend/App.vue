<script setup lang="ts">
import { ref, shallowRef, computed, watch, nextTick, onMounted } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { diffChars } from "diff";
import {
  BookOpen,
  Library,
  Plus,
  Search,
  X,
  History,
  Archive,
  ChevronRight,
  ChevronLeft,
  ChevronDown,
  Settings2,
  Lock,
  Unlock,
  ArrowUp,
  ArrowDown,
  FileText,
  FolderOpen,
  PanelRight,
  Save,
  Download,
  Check,
  Feather,
  Users,
  Layers,
  Network,
  ListChecks,
  Clock3,
  Database,
  Maximize2,
  Minimize2,
  PenLine,
  RotateCcw,
  BookMarked,
  Link2,
  HardDrive,
  Trash2,
  Info,
  FolderInput,
  Eye,
  Workflow,
  GitBranch,
  ArrowRight,
} from "lucide-vue-next";
import Memory from "./Memory.vue";
import MemoryFields from "./MemoryFields.vue";
import CharacterFields from "./CharacterFields.vue";
import characterGroups from "./character.json";
import Theme from "./Theme.vue";
import Ink from "./Ink.vue";
type Doc = Record<string, any>;
const types: Record<string, string> = {
  novel: "全书设定",
  idea: "创意候选",
  volume: "卷",
  arc: "剧情单元",
  chapter: "章节",
  scene: "场景",
  character: "人物",
  relation: "人物关系",
  knowledge: "角色认知",
  reveal: "读者已知",
  item: "物品",
  skill: "技能",
  faction: "势力",
  location: "地点",
  rule: "世界规则",
  event: "事件",
  fact: "事实",
  foreshadowing: "伏笔",
  plot: "剧情线",
  task: "任务",
  issue: "问题",
  preference: "写作偏好",
};
const sections = [
  {
    name: "大纲",
    icon: BookOpen,
    kinds: ["novel", "volume", "arc", "chapter", "scene"],
  },
  { name: "构思", icon: Feather, kinds: ["idea", "plot", "preference"] },
  {
    name: "人物",
    icon: Users,
    kinds: ["character", "relation", "knowledge", "reveal"],
  },
  {
    name: "世界",
    icon: Layers,
    kinds: ["item", "skill", "location", "faction", "rule"],
  },
  { name: "剧情", icon: Network, kinds: ["event", "fact", "foreshadowing"] },
  { name: "待办", icon: ListChecks, kinds: ["task", "issue"] },
  { name: "归档", icon: Archive, kinds: [] },
];
const fieldMap: Record<string, string[]> = {
  novel: ["题材", "目标章节", "目标字数", "核心设定", "结局方向", "每章字数"],
  volume: ["起始状态", "核心冲突", "高潮", "结束状态"],
  arc: ["阶段目标", "阻力", "关键转折"],
  chapter: ["视角", "时间地点", "本章目标", "禁写内容", "收尾"],
  scene: ["目标", "转折"],
  character: ["别名", "年龄", "身份", "动机"],
  relation: ["关系双方", "关系方向", "转折原因"],
  knowledge: ["获知方式", "是否误解"],
  reveal: ["范围"],
  item: ["类型", "初始持有人", "用途", "限制"],
  skill: ["能力", "代价"],
  location: ["所属区域"],
  faction: ["成员", "目标"],
  rule: ["适用范围", "例外"],
  idea: ["主角", "困境", "转折", "结局"],
  plot: ["目标", "阶段"],
  task: ["期限", "完成依据"],
  issue: ["严重度", "处理建议"],
  fact: ["属性", "原值", "变为"],
  event: [
    "情境",
    "行为",
    "动机",
    "取舍",
    "代价",
    "标签",
    "结果",
    "属性",
    "原值",
    "变为",
    "故事时间",
    "前因",
  ],
  foreshadowing: ["预计回收", "实际回收"],
  preference: ["适用范围", "偏好", "禁止事项"],
};
const statuses = [
  "草稿",
  "计划中",
  "待审",
  "进行中",
  "受阻",
  "完成",
  "取消",
  "已采纳",
  "部分揭露",
  "已回收",
  "延期",
  "定稿",
];
const library = ref<Doc[]>([]),
  shelf = ref(true),
  shelfView = ref<"active" | "archive" | "trash">("active"),
  deletedBooks = ref<Doc[]>([]),
  shelfBook = ref<Doc>(),
  novel = ref(""),
  records = shallowRef<Doc[]>([]),
  rev = ref(0),
  doc = ref<Doc>(),
  base = ref<Doc>(),
  section = ref(0),
  kind = ref(""),
  filter = ref(""),
  tabs = ref<string[]>([]),
  fold = ref<string[]>([]);
const modal = ref(""),
  notice = ref(""),
  error = ref(""),
  busy = ref(false),
  composing = ref(false),
  focus = ref(false),
  right = ref(true),
  zoom = ref(18),
  line = ref(1.95),
  conflict = ref(false),
  external = ref<Doc>(),
  tab = ref("详情"),
  draft = ref<Doc>({});
const hits = ref<Doc[]>([]),
  total = ref(0),
  key = ref(""),
  versions = ref<Doc[]>([]),
  past = ref<Doc>(),
  files = ref<string[]>([]),
  searchMode = ref(""),
  hybrid = ref(false),
  searching = ref(false),
  transfer = ref<Doc>(),
  imported = ref<Doc>(),
  importing = ref(false),
  addLink = ref(""),
  custom = ref(""),
  treeFilter = ref(""),
  impactTotal = ref(0),
  exportKind = ref("txt"),
  onlyFinal = ref(false),
  single = ref(false),
  impact = ref<Doc[]>([]),
  bodyEl = ref<HTMLTextAreaElement>(),
  timer = ref(0);
const workflow = ["规划", "写前核对", "正文", "审校", "提取", "复核"];
const stepCount = computed(
  () => workflow.filter((key) => doc.value?.fields[key] === "完成").length,
);
const memoryModes = [
  "context",
  "snapshot",
  "impact",
  "review",
  "behavior",
] as const;
type MemoryMode = (typeof memoryModes)[number];
const memoryMode = computed(() => memoryModes.find((x) => x === modal.value));
function openMemory(mode: MemoryMode) {
  if (mode !== "impact" && !chapters.value.length) {
    flash("请先创建章节");
    return;
  }
  modal.value = mode;
}
const active = computed(() => records.value.filter((x) => !x.archived)),
  lookup = computed(() => new Map(records.value.map((x) => [x.id, x]))),
  title = (id: string) => lookup.value.get(id)?.title || "未找到记录";
const tree = computed(() => {
  const m = new Map<string, Doc[]>();
  for (const x of active.value.filter(
    (r) => sections[0].kinds.includes(r.kind) && r.kind != "novel",
  )) {
    const id = x.parent || "book";
    if (!m.has(id)) m.set(id, []);
    m.get(id)!.push(x);
  }
  const rows: Doc[] = [];
  function add(id: string, level: number, hidden: boolean) {
    for (const r of m.get(id) || []) {
      rows.push({ ...r, level, hidden, sub: m.has(r.id) });
      add(r.id, level + 1, hidden || fold.value.includes(r.id));
    }
  }
  if (lookup.value.get("book")) rows.push(lookup.value.get("book")!);
  add("book", 0, false);
  return rows;
});
const chapters = computed(() => tree.value.filter((r) => r.kind == "chapter"));
const stats = computed(() => ({
  words: chapters.value.reduce((t, r) => t + r.words, 0),
  written: chapters.value.filter((r) => r.words).length,
}));
const visible = computed(() => {
  const list =
    section.value == 0
      ? tree.value
      : section.value == 6
        ? records.value.filter((r) => r.archived)
        : active.value.filter((r) =>
            sections[section.value].kinds.includes(r.kind),
          );
  const q = treeFilter.value.trim();
  return list.filter(
    (r) =>
      (!kind.value || r.kind == kind.value) &&
      (!r.hidden || q) &&
      r.title.includes(q),
  );
});
// The catalog is an immutable snapshot. Keep the tree and result filters
// global; only materialize the visible page of rows in the WebView.
const pageSize = 150;
const treePage = ref(0);
const treePane = ref<HTMLElement>();
const pages = computed(() =>
  Math.max(1, Math.ceil(visible.value.length / pageSize)),
);
const treeItems = computed(() =>
  visible.value.slice(
    treePage.value * pageSize,
    (treePage.value + 1) * pageSize,
  ),
);
watch([section, kind, treeFilter], () => {
  treePage.value = 0;
});
watch(pages, (count) => {
  treePage.value = Math.min(treePage.value, count - 1);
});
watch(
  [treePage, treeFilter, section, kind],
  () => {
    treePane.value?.scrollTo(0, 0);
  },
  { flush: "post" },
);
const filtered = computed(() => {
  const source =
    shelfView.value === "trash"
      ? deletedBooks.value
      : library.value.filter(
          (r) => r.archived === (shelfView.value === "archive"),
        );
  return source.filter((r) => r.title.includes(filter.value));
});
const characterKeys = new Set(
  characterGroups.flatMap((group) => Object.keys(group.fields)),
);
const meta = computed(() =>
  doc.value
    ? Array.from(
        new Set([
          ...(fieldMap[doc.value.kind] || []),
          ...Object.keys(doc.value.fields).filter(
            (f) =>
              (doc.value?.kind !== "chapter" || !workflow.includes(f)) &&
              (doc.value?.kind !== "character" || !characterKeys.has(f)),
          ),
        ]),
      )
    : [],
);
const dirty = computed(
  () => !!doc.value && JSON.stringify(doc.value) !== JSON.stringify(base.value),
);
const words = computed(
  () => Array.from((doc.value?.body || "").replace(/\s/g, "")).length,
);
const allowed = (k: string) =>
  (
    ({
      volume: [],
      arc: ["volume"],
      chapter: ["volume", "arc"],
      scene: ["chapter"],
    }) as Record<string, string[]>
  )[k] || [];
const parents = (k: string) =>
  active.value.filter((x) => allowed(k).includes(x.kind));
const linked = computed(() =>
  active.value.filter(
    (x) =>
      x.links.includes(doc.value?.id) ||
      [x.source, x.viewer, x.subject, x.due].includes(doc.value?.id),
  ),
);
const cacheKey = () => "draft-" + novel.value + "-" + doc.value?.id;
const uuid = () =>
  Array.from(crypto.getRandomValues(new Uint8Array(16)), (v) =>
    v.toString(16).padStart(2, "0"),
  ).join("");
const date = (ms: number) =>
  new Date(ms).toLocaleString("zh-CN", {
    year: "numeric",
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
const copy = (x: any) => JSON.parse(JSON.stringify(x));
function flash(text: string) {
  notice.value = text;
  clearTimeout(timer.value);
  timer.value = window.setTimeout(() => (notice.value = ""), 3800);
}
function fail(e: any) {
  error.value = String(e);
}
const api = async (name: string, args: Doc = {}) =>
  invoke<any>("operate", { name, args: { novel_id: novel.value, ...args } });
let shelfRead = 0;
async function loadShelf() {
  const request = ++shelfRead;
  const books = await api("list_novels");
  const trash =
    shelfView.value === "trash" ? await api("list_deleted_novels") : [];
  if (request !== shelfRead) return;
  library.value = books;
  deletedBooks.value = trash;
}
async function switchShelf(view: "active" | "archive" | "trash") {
  shelfView.value = view;
  filter.value = "";
  await loadShelf();
}
function askDelete(book: Doc) {
  shelfBook.value = book;
  modal.value = "deleteBook";
}
async function moveBook(book: Doc, deleting: boolean) {
  if (busy.value) return;
  busy.value = true;
  try {
    await api(deleting ? "delete_novel" : "restore_novel", {
      novel_id: book.novel_id,
      title: book.title,
      base_rev: book.book_rev,
    });
    if (!deleting) {
      shelfView.value = book.archived ? "archive" : "active";
      filter.value = "";
    }
    flash(
      deleting
        ? "已移入回收站，可在书架恢复"
        : book.archived
          ? "已恢复到已归档"
          : "作品已恢复",
    );
  } finally {
    modal.value = "";
    shelfBook.value = undefined;
    busy.value = false;
    await loadShelf();
  }
}
async function showFiles() {
  await invoke("show_files", { novelId: shelf.value ? "" : novel.value });
}
async function openTransfer() {
  transfer.value = await api("transfer_info");
  imported.value = undefined;
  modal.value = "transfer";
}
async function importBackups() {
  if (importing.value) return;
  importing.value = true;
  try {
    imported.value = await api("import_backups");
    if (imported.value!.imported.length) {
      shelfView.value = "active";
      filter.value = "";
    }
    await loadShelf();
  } finally {
    importing.value = false;
  }
}
async function sync() {
  const r = await api("index");
  records.value = r.data;
  rev.value = r.book_rev;
}
async function openBook(id: string) {
  novel.value = id;
  await sync();
  shelf.value = false;
  hits.value = [];
  key.value = "";
  total.value = 0;
  searchMode.value = "";
  chooseSection(0);
  single.value = false;
  tabs.value = [];
  fold.value = [];
  doc.value = undefined;
  base.value = undefined;
  const last = lookup.value.get("book")?.archived
    ? "book"
    : localStorage.getItem("last-" + id) || "book";
  await select(lookup.value.get(last)?.archived === false ? last : "book");
}
async function leave() {
  if (!(await settle())) return;
  await loadShelf();
  shelf.value = true;
  modal.value = "";
  doc.value = undefined;
  base.value = undefined;
  novel.value = "";
}
function setDoc(d: Doc) {
  base.value = copy(d);
  doc.value = d;
  conflict.value = false;
  external.value = undefined;
}
async function select(id: string, force = false) {
  if (!force && !(await settle())) return;
  const r = await api("get_records", { id });
  if (r.book_rev != rev.value) {
    await sync();
    if (r.data.version !== lookup.value.get(id)?.version)
      return select(id, true);
  }
  setDoc(r.data);
  modal.value = "";
  tab.value = "详情";
  addLink.value = "";
  custom.value = "";
  const next =
    r.data.archived && id != "book"
      ? 6
      : sections.findIndex((x) => x.kinds.includes(r.data.kind));
  if (section.value != next || (kind.value && kind.value != r.data.kind))
    chooseSection(next);
  tabs.value = [...tabs.value.filter((k) => k !== id), id].slice(-6);
  localStorage.setItem("last-" + novel.value, id);
  const cached = localStorage.getItem(cacheKey());
  if (cached && !r.data.locked && !r.data.archived) {
    const v = JSON.parse(cached);
    if (v.version === r.data.version) {
      if (JSON.stringify(v) !== JSON.stringify(r.data)) {
        doc.value = v;
        flash("已恢复未保存草稿");
      }
    } else {
      external.value = copy(r.data);
      doc.value = v;
      conflict.value = true;
      modal.value = "conflict";
    }
  }
  await nextTick();
  if (bodyEl.value) bodyEl.value.scrollTop = 0;
  const idx = visible.value.findIndex((item) => item.id === id);
  if (idx >= 0) {
    treePage.value = Math.floor(idx / pageSize);
    await nextTick();
    treePane.value?.querySelector(".on")?.scrollIntoView({ block: "nearest" });
  }
}
function chooseSection(i: number) {
  section.value = i;
  kind.value = "";
  treeFilter.value = "";
}
async function commit(changes: Doc[], extra: Doc = {}) {
  const r = await api("apply_changes", {
    request_id: uuid(),
    base_rev: rev.value,
    changes,
    ...extra,
  });
  if (r.warning) fail(r.warning);
  await sync();
  return r;
}
async function settle() {
  return (!dirty.value && !conflict.value) || (await save());
}
let saving: Promise<boolean> | undefined;
async function save(): Promise<boolean> {
  if (saving) {
    await saving;
    return !dirty.value;
  }
  if (conflict.value) {
    modal.value = "conflict";
    return false;
  }
  if (!doc.value || !dirty.value) return true;
  const d = copy(doc.value),
    ck = cacheKey();
  if (!d.title.trim()) {
    fail("请填写标题");
    return false;
  }
  busy.value = true;
  saving = (async () => {
    try {
      const r = await commit([{ ...d, expected_version: d.version }]);
      const saved = await api("get_records", { id: d.id });
      if (JSON.stringify(doc.value) === JSON.stringify(d)) {
        localStorage.removeItem(ck);
        setDoc(saved.data);
      } else if (doc.value) {
        doc.value.version = saved.data.version;
        base.value = saved.data;
      }
      if (r.review_required?.length)
        flash("关联记录待复核 · " + r.review_required.length);
      return !dirty.value;
    } catch (e) {
      if (String(e).includes("VERSION_CONFLICT")) await diffExternal();
      else fail(e);
      return false;
    } finally {
      busy.value = false;
      saving = undefined;
    }
  })();
  return saving;
}
async function diffExternal() {
  const r = await api("get_records", { id: doc.value!.id });
  external.value = r.data;
  conflict.value = true;
  modal.value = "conflict";
}
async function resolve(keep: boolean) {
  const d = copy(doc.value);
  const r = await api("get_records", { id: d.id });
  if (r.data.version !== external.value?.version) {
    external.value = r.data;
    flash("又有新版本，请重新比较");
    return;
  }
  await sync();
  if (r.book_rev !== rev.value) {
    await diffExternal();
    return;
  }
  localStorage.removeItem(cacheKey());
  setDoc(r.data);
  if (keep) {
    doc.value = { ...d, version: r.data.version };
    flash("保留本机内容，核对后再保存");
  }
  modal.value = "";
}
function newForm(k: string) {
  let p = doc.value;
  while (p && !allowed(k).includes(p.kind)) p = lookup.value.get(p.parent);
  draft.value = {
    kind: k,
    parent: p?.id || "",
    ...(k === "novel" ? {} : { source: "", subject: "", viewer: "", due: "" }),
    title: "",
    body: "",
    fields: {},
  };
  modal.value = "new";
  nextTick(() => document.getElementById("newtitle")?.focus());
}
function newCharacterIssue(chapterId: string, personId: string) {
  newForm("issue");
  Object.assign(draft.value, {
    source: chapterId,
    links: [personId],
    title: `${title(personId)} · ${title(chapterId)}的选择待核对`.slice(0, 160),
  });
}
async function create() {
  if (!draft.value.title.trim() || busy.value || !(await settle())) return;
  busy.value = true;
  try {
    if (draft.value.kind === "novel") {
      const r = await api("create_novel", {
        ...draft.value,
        request_id: uuid(),
      });
      shelfView.value = "active";
      filter.value = "";
      await openBook(r.novel_id);
    } else {
      const r = await commit([draft.value]);
      await select(r.saved[0].id, true);
    }
  } finally {
    busy.value = false;
  }
}
async function patch(p: Doc) {
  if (!(await settle())) return;
  const d = doc.value!;
  await commit([{ id: d.id, expected_version: d.version, ...p }]);
  await select(d.id, true);
}
async function toggleArchive() {
  const d = doc.value!;
  if (d.archived) {
    await patch({ archived: false });
    return;
  }
  if (!(await settle())) return;
  const graph = (
    await api("analyze_change_impact", { id: d.id, at_rev: rev.value })
  ).data;
  impact.value = graph.items;
  impactTotal.value = graph.total;
  modal.value = "archive";
}
async function archiveNow() {
  const id = doc.value!.id;
  await patch({ archived: true });
  if (id === "book") await leave();
  else await select("book");
}
async function move(dir: number) {
  if (!(await settle())) return;
  const d = doc.value!,
    ls = active.value.filter(
      (x) =>
        (x.parent || "book") == (d.parent || "book") &&
        x.kind !== "novel" &&
        sections[0].kinds.includes(x.kind),
    );
  const other = ls[ls.findIndex((x) => x.id === d.id) + dir];
  if (!other) return;
  await commit(
    [d, other].map((x, i) => ({
      id: x.id,
      expected_version: x.version,
      pos: i ? d.pos : other.pos,
    })),
  );
  await select(d.id, true);
}
async function history() {
  if (!(await settle())) return;
  versions.value = (
    await api("list_versions", { id: doc.value!.id, limit: 200 })
  ).data.items;
  await compare(versions.value[1]?.version || doc.value!.version);
  modal.value = "history";
}
async function compare(version: number) {
  past.value = (await api("get_records", { id: doc.value!.id, version })).data;
}
const diffs = computed(
  () =>
    diffChars(past.value?.body || "", doc.value?.body || "", {
      maxEditLength: 4500,
    }) || [],
);
async function restore() {
  const d = doc.value!;
  await api("restore_version", {
    request_id: uuid(),
    id: d.id,
    expected_version: d.version,
    base_rev: rev.value,
    source_version: past.value!.version,
  });
  await sync();
  await select(d.id, true);
  flash("已恢复为新版本，请复核关联资料");
}
let searchEpoch = 0;
watch(
  [key, hybrid],
  () => {
    ++searchEpoch;
    hits.value = [];
    searchMode.value = "";
    queryWarning.value = "";
    total.value = 0;
    searching.value = false;
  },
  { flush: "sync" },
);
const queryWarning = ref(""),
  indexing = ref(false),
  indexProgress = ref(""),
  stopIndex = ref(false);
const auditResult = ref<Doc>(),
  auditRev = ref(0);
let resultRev: number | undefined;
async function auditMemory(more = false) {
  const id = novel.value;
  const r = await api("audit_memory", {
    offset: more ? auditResult.value?.items.length : 0,
    ...(more ? { at_rev: auditRev.value } : {}),
  });
  if (id !== novel.value) return;
  auditRev.value = r.book_rev;
  if (more && auditResult.value) auditResult.value.items.push(...r.data.items);
  else auditResult.value = r.data;
  modal.value = "audit";
}
async function buildIndex() {
  if (indexing.value) return;
  indexing.value = true;
  stopIndex.value = false;
  const id = novel.value;
  indexProgress.value = "正在本机整理正文与设定…";
  try {
    do {
      const resp = await api("build_memory_index");
      if (novel.value !== id) return;
      const { indexed, total, new: count } = resp.data;
      indexProgress.value = "本地向量已覆盖 " + indexed + " / " + total + " 段";
      if (indexed >= total || count === 0) break;
    } while (!stopIndex.value && modal.value === "search");
  } catch (e) {
    indexProgress.value = String(e);
  } finally {
    indexing.value = false;
  }
}
watch(modal, (m) => {
  if (m !== "search") {
    stopIndex.value = true;
    indexProgress.value = "";
  }
});
async function search(more = false) {
  if (!key.value.trim() || searching.value) return;
  const token = ++searchEpoch;
  searching.value = true;
  try {
    const r = await api(hybrid.value ? "hybrid_search" : "search_text", {
      query: key.value,
      offset: more ? hits.value.length : 0,
      ...(more ? { at_rev: resultRev } : {}),
    });
    if (token !== searchEpoch) return;
    hits.value = [...(more ? hits.value : []), ...r.data.items];
    total.value = r.data.total;
    searchMode.value = r.data.mode || "全文";
    resultRev = r.book_rev;
    queryWarning.value =
      r.data.warning ||
      (r.data.indexed < r.data.chunks
        ? "语义索引尚未覆盖全文，可继续构建。"
        : "");
  } finally {
    if (token === searchEpoch) searching.value = false;
  }
}
function openSearch() {
  modal.value = "search";
  nextTick(() => document.getElementById("query")?.focus());
}
async function backups() {
  if (doc.value?.kind !== "chapter") single.value = false;
  files.value = await api("backups");
  modal.value = "data";
}
async function backup() {
  await api("backup");
  await backups();
  flash("备份已创建并校验");
}
async function recover(file: string) {
  const id = await api("restore_backup", { file });
  await openBook(id);
  flash("已打开独立副本，原书保留");
}
async function exportText() {
  await api("export", {
    markdown: exportKind.value === "md",
    final_only: onlyFinal.value,
    id: single.value ? doc.value?.id : "",
  });
  await showFiles();
  flash("导出完成");
}
function newField() {
  if (custom.value.trim() && doc.value) {
    doc.value.fields[custom.value.trim()] ??= "";
    custom.value = "";
  }
}
let auto = 0;
watch(
  doc,
  (current, previous) => {
    clearTimeout(auto);
    if (!doc.value) return;
    if (!dirty.value) {
      if (current === previous) localStorage.removeItem(cacheKey());
      return;
    }
    try {
      localStorage.setItem(cacheKey(), JSON.stringify(doc.value));
    } catch {
      fail("本机草稿暂存失败，请立即保存");
    }
    auto = window.setTimeout(() => {
      if (
        !composing.value &&
        !conflict.value &&
        !modal.value &&
        !busy.value &&
        dirty.value
      )
        save();
    }, 12000);
  },
  { deep: true, flush: "post" },
);
async function poll() {
  if (busy.value || modal.value || document.hidden) return;
  if (shelf.value) {
    await loadShelf();
    return;
  }
  if (!doc.value || conflict.value) return;
  const id = novel.value,
    prev = rev.value,
    target = doc.value.id;
  const v = await api("get_novel");
  if (
    id != novel.value ||
    busy.value ||
    rev.value !== prev ||
    v.book_rev === prev ||
    target !== doc.value?.id
  )
    return;
  if (dirty.value) {
    await diffExternal();
    return;
  }
  const fresh = await api("index");
  if (
    id != novel.value ||
    busy.value ||
    dirty.value ||
    rev.value !== prev ||
    target !== doc.value?.id
  )
    return;
  records.value = fresh.data;
  rev.value = fresh.book_rev;
  if (
    lookup.value.get(target)?.version !== doc.value.version ||
    lookup.value.get(target)?.review !== doc.value.review
  )
    await select(target);
  flash("已同步作品库的外部修改");
}
onMounted(async () => {
  await loadShelf();
  setInterval(() => poll().catch(fail), 3500);
  window.addEventListener("keydown", (e) => {
    if (e.isComposing) return;
    if (e.key === "Escape") {
      modal.value = "";
      focus.value = false;
    }
    if (!(e.metaKey || e.ctrlKey) || shelf.value || modal.value) return;
    if (e.key.toLowerCase() === "s") {
      e.preventDefault();
      save();
    }
    if (e.key.toLowerCase() === "f") {
      e.preventDefault();
      openSearch();
    }
  });
});
defineExpose({ fail });
</script>
<template>
  <div
    class="app"
    @compositionstart="composing = true"
    @compositionend="composing = false"
  >
    <template v-if="shelf">
      <header>
        <div class="brand">
          <span class="mark"><BookOpen /></span>Novel Studio
          <span class="badge version">V2.1</span>
        </div>
        <i /> <Theme /><button @click="openTransfer">
          <FolderInput />迁移作品</button
        ><button @click="showFiles"><FolderOpen />作品目录</button
        ><button @click="modal = 'help'"><Info />使用指南</button>
      </header>
      <div class="home">
        <div class="wrapper">
          <div class="hero">
            <Ink />
            <div class="copy">
              <small>私 人 创 作 空 间</small>
              <h1>我的书架</h1>
              <button class="primary" @click="newForm('novel')">
                <Plus />新建作品
              </button>
            </div>
          </div>
          <div class="row shelfTabs">
            <button
              :class="{ selected: shelfView === 'active' }"
              @click="switchShelf('active')"
            >
              全部作品
              <b>{{ library.filter((r) => !r.archived).length }}</b></button
            ><button
              :class="{ selected: shelfView === 'archive' }"
              @click="switchShelf('archive')"
            >
              已归档</button
            ><button
              :class="{ selected: shelfView === 'trash' }"
              @click="switchShelf('trash')"
            >
              回收站</button
            ><i /><label class="finder"
              ><Search /><input placeholder="搜索书名" v-model="filter"
            /></label>
          </div>
          <div class="grid">
            <div
              class="book-card"
              v-for="(book, i) in filtered"
              :key="book.novel_id"
            >
              <button
                class="book"
                :disabled="busy"
                :title="book.title"
                :aria-label="
                  shelfView === 'trash'
                    ? '恢复《' + book.title + '》'
                    : book.title
                "
                @click="
                  shelfView === 'trash'
                    ? moveBook(book, false)
                    : openBook(book.novel_id)
                "
              >
                <div class="cover" :class="'c' + (i % 4)">
                  <strong>{{ book.title.slice(0, 8) }}</strong><BookOpen />
                </div>
                <div class="bookdesc">
                  <h3>{{ book.title }}</h3>
                  <span
                    >{{ book.fields.题材 || "未分类" }} ·
                    {{ book.status }}</span
                  >
                  <p>
                    {{
                      book.body || book.fields.核心设定 || "打开作品，开始创作"
                    }}
                  </p>
                  <small v-if="shelfView === 'trash'" class="restore-book"
                    ><RotateCcw />{{
                      book.archived ? "恢复到已归档" : "恢复作品"
                    }}</small
                  >
                  <small v-else>{{ date(book.updated) }} 更新</small>
                </div>
                <ChevronRight />
              </button>
              <button
                v-if="shelfView !== 'trash'"
                class="delete-book"
                :disabled="busy"
                title="删除作品"
                :aria-label="'删除《' + book.title + '》'"
                @click="askDelete(book)"
              >
                <Trash2 />
              </button>
            </div>
            <button
              v-if="!filter && shelfView === 'active'"
              class="newbook"
              @click="newForm('novel')"
            >
              <div class="addcover"><Plus /></div>
              <div>
                <h3>{{ library.length ? "创建新作品" : "写下第一本书" }}</h3>
                <p>从一个故事灵感开始</p>
              </div>
            </button>
          </div>
          <div
            class="empty"
            v-if="!filtered.length && (shelfView !== 'active' || filter)"
          >
            {{
              shelfView === "trash" && !filter
                ? "回收站是空的"
                : "没有匹配的作品"
            }}
          </div>
          <div class="hint">
            <HardDrive />作品保存在本机　·　前往 Codex 讨论大纲、续写与修订
          </div>
        </div>
      </div></template
    >
    <template v-else-if="doc">
      <header>
        <button v-if="!focus" @click="leave"><Library />书架</button
        ><span class="divider" /><strong class="bookname">{{
          title("book")
        }}</strong
        ><i /> <Theme v-if="!focus" /><button
          v-if="!focus"
          @click="openSearch"
          title="⌘F"
        >
          <Search />全书搜索</button
        ><button v-if="!focus" @click="history"><History />版本</button
        ><button
          v-if="!focus"
          @click="
            async () => {
              if (await settle()) await backups();
            }
          "
        >
          <Database />备份与导出
        </button>
        <button
          :title="focus ? '退出专注' : '专注模式'"
          @click="focus = !focus"
        >
          <Minimize2 v-if="focus" /><Maximize2 v-else />
        </button>
        <button v-if="!focus" @click="right = !right" title="切换侧栏">
          <PanelRight />
        </button>
        <button
          class="primary"
          @click="save"
          :disabled="busy || !dirty || doc.locked"
        >
          <Save />{{ busy ? "保存中" : "保存" }}
        </button>
      </header>
      <div class="work">
        <template v-if="!focus">
          <nav>
            <button
              v-for="(m, i) in sections"
              :key="m.name"
              @click="chooseSection(i)"
              :class="{ on: section == i }"
            >
              <component :is="m.icon" />{{ m.name }}</button
            ><i /><button title="创作上下文" @click="openMemory('context')">
              <Eye />记忆</button
            ><button @click="modal = 'help'"><Info />指南</button>
          </nav>
          <aside class="directory">
            <div class="row">
              <h3>
                {{ sections[section].name }}{{ section === 0 ? "目录" : "" }}
              </h3>
              <i /><button
                class="pale"
                v-if="section != 6"
                @click="
                  newForm(
                    kind && kind != 'novel'
                      ? kind
                      : section == 0
                        ? 'chapter'
                        : sections[section].kinds[0],
                  )
                "
                title="新建记录"
              >
                <Plus />
              </button>
            </div>
            <div class="row" v-if="section > 0 && section != 6">
              <select v-model="kind">
                <option value="">所有分类</option>
                <option v-for="k in sections[section].kinds" :value="k">
                  {{ types[k] }}
                </option>
              </select>
            </div>
            <label class="finder"
              ><Search /><input placeholder="筛选标题" v-model="treeFilter"
            /></label>
            <div class="treelist" ref="treePane">
              <button
                v-for="r in treeItems"
                :key="r.id"
                :style="{ paddingLeft: 8 + (r.level || 0) * 12 + 'px' }"
                :class="{ on: doc.id === r.id }"
                @click="select(r.id)"
              >
                <component
                  v-if="r.sub"
                  :is="fold.includes(r.id) ? ChevronRight : ChevronDown"
                  @click.stop="
                    fold = fold.includes(r.id)
                      ? fold.filter((x) => x != r.id)
                      : [...fold, r.id]
                  "
                />
                <component
                  v-else
                  :is="
                    r.kind === 'chapter'
                      ? FileText
                      : r.kind === 'novel'
                        ? BookMarked
                        : PenLine
                  "
                />
                <span
                  ><small v-if="section !== 0 || r.kind !== 'chapter'">{{
                    types[r.kind]
                  }}</small
                  >{{ r.kind == "novel" ? "全书大纲" : r.title }}</span
                ><Lock v-if="r.locked" /><em v-if="r.review">!</em>
              </button>
              <div v-if="!visible.length" class="empty">暂无记录</div>
            </div>
            <div v-if="pages > 1" class="row tree-pages">
              <button
                aria-label="上一页"
                @click="treePage--"
                :disabled="!treePage"
              >
                <ChevronLeft />
              </button>
              <select v-model="treePage" aria-label="目录页码">
                <option v-for="page in pages" :key="page" :value="page - 1">
                  {{ (page - 1) * pageSize + 1 }}–{{
                    Math.min(page * pageSize, visible.length)
                  }}
                  / {{ visible.length }}
                </option>
              </select>
              <button
                aria-label="下一页"
                @click="treePage++"
                :disabled="treePage + 1 >= pages"
              >
                <ChevronRight />
              </button>
            </div>
            <template v-if="section == 0"
              ><button class="pale wide" @click="newForm('chapter')">
                <Plus />新建章节
              </button>
              <div class="row quick">
                <button @click="newForm('volume')">+ 卷</button
                ><button @click="newForm('arc')">+ 剧情单元</button
                ><button @click="newForm('scene')">+ 场景</button>
              </div></template
            >
            <button
              v-else-if="section != 6"
              class="pale wide"
              @click="newForm(kind || sections[section].kinds[0])"
            >
              <Plus />添加{{ types[kind] || "记录" }}
            </button>
          </aside></template
        >
        <main>
          <div class="tabs" v-if="!focus">
            <button
              v-for="id in tabs"
              :class="{ on: id === doc.id }"
              @click="select(id)"
            >
              {{ title(id)
              }}<X
                v-if="doc.id !== id"
                @click.stop="tabs = tabs.filter((t) => t !== id)"
              />
            </button>
          </div>
          <div v-if="conflict" class="warning">
            作品库已有新版本
            <button @click="modal = 'conflict'">比较并处理</button>
          </div>
          <div v-if="doc.archived || doc.locked || doc.review" class="warning">
            {{
              doc.archived
                ? "这条记录已归档"
                : doc.locked
                  ? "已锁定 · 只读"
                  : "原文有变化，关联内容待复核"
            }}<button v-if="doc.locked" @click="patch({ locked: false })">
              解除锁定</button
            ><button
              v-else-if="doc.archived"
              @click="patch({ archived: false })"
            >
              恢复</button
            ><button v-else @click="patch({ review: false })">已复核</button>
          </div>
          <div class="paper">
            <div class="row">
              <span class="badge">{{ types[doc.kind] }}</span><span
                class="muted"
                >{{ doc.status }}　·　v{{ doc.version }}</span
              ><i /><button @click="zoom = Math.max(14, zoom - 1)">A−</button
              ><button @click="zoom = Math.min(30, zoom + 1)">A+</button
              ><button
                title="切换行距"
                @click="line = line === 1.95 ? 2.4 : line === 2.4 ? 1.6 : 1.95"
              >
                <Settings2 />
              </button>
            </div>
            <input
              class="title"
              :readonly="doc.locked || doc.archived || busy"
              v-model="doc.title"
              placeholder="标题"
            />
            <textarea
              ref="bodyEl"
              class="body"
              :style="{ fontSize: zoom + 'px', lineHeight: line }"
              :readonly="doc.archived || doc.locked || busy"
              v-model="doc.body"
              :placeholder="
                doc.kind === 'novel'
                  ? '在这里写下故事的起点、核心冲突和结局方向……'
                  : doc.kind === 'chapter'
                    ? '从这一章的第一句话开始……'
                    : '记录' + types[doc.kind] + '的详细内容……'
              "
            />
          </div>
        </main>
        <aside class="inspector" v-if="right && !focus">
          <div class="tabs">
            <button
              v-for="k in ['详情', '关联', '管理']"
              :class="{ on: tab === k }"
              @click="tab = k"
            >
              {{ k }}
            </button>
          </div>
          <div class="details">
            <div
              class="memory-tools"
              v-if="tab === '详情' && doc.kind === 'chapter'"
            >
              <button class="pale wide" @click="openMemory('context')">
                <Eye />创作上下文
              </button>
              <button class="wide" @click="openMemory('review')">
                <Users />人物一致性复核
              </button>
              <details class="workflow">
                <summary>
                  <Workflow />创作流程
                  <span>{{ stepCount }} / {{ workflow.length }}</span>
                </summary>
                <div class="checks">
                  <label v-for="step in workflow" :key="step">
                    <input
                      type="checkbox"
                      v-model="doc.fields[step]"
                      true-value="完成"
                      false-value="待办"
                      :disabled="doc.archived || doc.locked || busy"
                    />{{ step }}
                  </label>
                </div>
              </details>
            </div>
            <div
              v-if="tab === '详情' && doc.kind === 'character'"
              class="memory-tools"
            >
              <button class="pale wide" @click="openMemory('behavior')">
                <History />回查人物行为
              </button>
            </div>
            <fieldset
              :disabled="doc.archived || doc.locked || busy"
              v-if="tab === '详情'"
            >
              <label
                >状态<select v-model="doc.status">
                  <option v-for="st in statuses">{{ st }}</option>
                </select></label
              >
              <label v-if="allowed(doc.kind).length"
                >所属目录<select v-model="doc.parent">
                  <option value="">顶层</option>
                  <option v-for="r in parents(doc.kind)" :value="r.id">
                    {{ r.title }}
                  </option>
                </select></label
              >
              <label
                v-if="['novel', 'chapter', 'arc', 'volume'].includes(doc.kind)"
                >{{ ["arc", "volume"].includes(doc.kind) ? "阶段回顾" : "摘要"
                }}<textarea
                  v-model="doc.summary"
                  rows="4"
                  :placeholder="
                    ['arc', 'volume'].includes(doc.kind)
                      ? '记录已写完的剧情，后续章节可查看回顾'
                      : '概括要点和变化'
                  "
                />
              </label>
              <MemoryFields
                :entry="doc"
                :chapters="chapters"
                :active="active"
                :types="types"
              />
              <CharacterFields
                v-if="
                  ['character', 'chapter', 'scene', 'relation'].includes(
                    doc.kind,
                  )
                "
                :key="doc.id"
                :entry="doc"
                :active="active"
              />
              <label v-for="f in meta" :key="f"
                >{{ f }}<input v-model="doc.fields[f]" placeholder="未填写"
              /></label>
              <div class="row">
                <input
                  v-model="custom"
                  @keydown.enter="newField"
                  placeholder="自定义字段名"
                /><button class="pale" @click="newField"><Plus /></button>
              </div>
            </fieldset>
            <template v-if="tab === '关联'">
              <fieldset :disabled="doc.archived || doc.locked">
                <label
                  >来源章节<select v-model="doc.source">
                    <option value="">无</option>
                    <option
                      v-for="x in chapters.filter((x) => x.id !== doc!.id)"
                      :value="x.id"
                    >
                      {{ x.title }}
                    </option>
                  </select></label
                >
                <label v-if="doc.source"
                  >原文短引<textarea rows="3" v-model="doc.excerpt" />
                </label>
                <label
                  >关联资料与前置事件<input
                    v-model="addLink"
                    placeholder="按标题查找"
                /></label>
                <select
                  @change="
                    (e) => {
                      const x = e.target as HTMLSelectElement;
                      if (x.value) {
                        doc!.links.push(x.value);
                        x.value = '';
                        addLink = '';
                      }
                    }
                  "
                >
                  <option value="">添加关联…</option>
                  <option
                    v-for="x in active
                      .filter(
                        (r) =>
                          r.id !== doc!.id &&
                          !doc!.links.includes(r.id) &&
                          r.title.includes(addLink),
                      )
                      .slice(0, 100)"
                    :value="x.id"
                  >
                    {{ types[x.kind] }} · {{ x.title }}
                  </option>
                </select>
              </fieldset>
              <button
                v-if="doc.source"
                class="record"
                @click="select(doc.source)"
              >
                来源 · {{ title(doc.source) }} v{{ doc.source_version }}
              </button>
              <div v-for="id in doc.links" class="row">
                <button class="record" @click="select(id)">
                  {{ title(id) }}</button><button
                  v-if="!doc.locked && !doc.archived"
                  @click="doc.links = doc.links.filter((x: string) => x !== id)"
                >
                  <X />
                </button>
              </div>
              <button class="pale wide" @click="openMemory('impact')">
                <GitBranch />修改影响
              </button>
              <h4>引用本条 · {{ linked.length }}</h4>
              <button v-for="r in linked" class="record" @click="select(r.id)">
                {{ types[r.kind] }} · {{ r.title }}
              </button>
              <button class="pale wide" @click="openMemory('snapshot')">
                <Clock3 />按章查看状态
              </button>
            </template>
            <template v-if="tab === '管理'"
              ><h4>当前版本 v{{ doc.version }}</h4>
              <p>{{ doc.actor }} · {{ date(doc.modified) }}</p>
              <button class="record" @click="history">
                <History />比较与恢复版本</button
              ><button
                class="record"
                v-if="!doc.archived"
                @click="patch({ locked: !doc.locked })"
              >
                <Lock />{{ doc.locked ? "解锁" : "锁定记录" }}
              </button>
              <div
                class="row"
                v-if="
                  sections[0].kinds.includes(doc.kind) && doc.kind != 'novel'
                "
              >
                <button @click="move(-1)"><ArrowUp />上移</button
                ><button @click="move(1)"><ArrowDown />下移</button>
              </div>
              <button v-if="!doc.locked" class="record" @click="toggleArchive">
                <Archive />{{ doc.archived ? "恢复" : "归档"
                }}{{ doc.kind === "novel" ? "整本书" : "记录" }}
              </button>
              <button class="record" @click="openMemory('impact')">
                <GitBranch />修改影响
              </button>
              <button class="record" @click="openMemory('snapshot')">
                <Clock3 />世界状态
              </button>
              <button class="record" @click="openMemory('behavior')">
                <History />回查人物行为
              </button>
              <button class="record" @click="openMemory('review')">
                <Users />人物一致性复核
              </button>
              <button class="record" @click="auditMemory()">
                <ListChecks />记忆核查
              </button>
              <h4>待复核与未完成事项</h4>
              <button
                v-for="r in active.filter(
                  (r) =>
                    r.review ||
                    (['task', 'issue', 'foreshadowing'].includes(r.kind) &&
                      !['完成', '已回收', '取消'].includes(r.status)),
                )"
                class="record"
                @click="select(r.id)"
              >
                {{ types[r.kind] }} · {{ r.title }}
              </button>
            </template>
          </div>
        </aside>
      </div>
      <footer>
        <span>已写 {{ stats.written }} / {{ chapters.length }} 章</span
        ><span>全书 {{ stats.words.toLocaleString() }} 字</span><i /><span
          >当前 {{ words }} 字</span
        ><span>修订 {{ rev }}</span
        ><span>{{
          conflict ? "存在冲突" : dirty ? "本机草稿 · 待保存" : "已保存到作品库"
        }}</span>
      </footer>
    </template>
    <div v-if="modal" class="overlay" @mousedown.self="modal = ''">
      <article
        :class="{
          large: ['history', 'conflict'].includes(modal) || !!memoryMode,
        }"
      >
        <button class="close" @click="modal = ''" aria-label="关闭">
          <X />
        </button>
        <Memory
          v-if="memoryMode && doc"
          :mode="memoryMode"
          :chapters="chapters"
          :active="active"
          :current="doc"
          :types="types"
          :title="title"
          :api="api"
          :dirty="dirty"
          @open="select($event)"
          @issue="newCharacterIssue"
        />
        <template v-if="modal === 'deleteBook' && shelfBook">
          <h2>删除作品</h2>
          <p class="delete-title">
            要将《{{ shelfBook.title }}》移入回收站吗？
          </p>
          <p>
            上次更新 {{ date(shelfBook.updated) }} · 修订
            {{ shelfBook.book_rev }}
          </p>
          <p>
            正文、人物资料、历史版本和书内备份会一起保留。可在书架的「回收站」恢复整本书。
          </p>
          <div class="row">
            <i /><button @click="modal = ''" :disabled="busy">取消</button>
            <button
              class="primary"
              :disabled="busy"
              @click="moveBook(shelfBook, true)"
            >
              移入回收站
            </button>
          </div>
        </template>
        <template v-if="modal === 'transfer' && transfer">
          <h2>迁移作品</h2>
          <p>
            在原电脑打开作品，选择“备份与导出 → 完整备份”，从作品目录复制生成的
            .bak 文件。备份含正文、历史版本与私人资料，请妥善保管。
          </p>
          <h4>在这台电脑导入</h4>
          <p>
            打开作品目录，将可信的 .bak
            文件放进下面的收件目录，然后点击导入。每份有效备份将恢复成独立副本。
          </p>
          <code class="transfer-path">{{ transfer.inbox }}</code>
          <div class="row">
            <button class="pale" @click="showFiles">
              <FolderOpen />打开作品目录
            </button>
            <button
              class="primary"
              @click="importBackups"
              :disabled="importing"
            >
              <FolderInput />{{ importing ? "校验并导入中…" : "导入全部备份" }}
            </button>
          </div>
          <template v-if="imported">
            <h4>导入结果</h4>
            <p v-if="!imported.imported.length && !imported.errors.length">
              没有找到可导入的备份。
            </p>
            <p v-else>
              已导入 {{ imported.imported.length }} 本，失败
              {{ imported.errors.length }} 本。
            </p>
            <p v-for="line in imported.errors" class="warning">{{ line }}</p>
            <button
              v-for="b in library.filter((x) =>
                imported?.imported.includes(x.novel_id),
              )"
              class="record"
              @click="openBook(b.novel_id)"
            >
              {{ b.title }} <ArrowRight />
            </button>
          </template>
        </template>
        <form v-if="modal === 'new'" @submit.prevent="create">
          <h2>{{ shelf ? "新建作品" : "新建" + types[draft.kind] }}</h2>
          <p v-if="draft.kind === 'issue' && draft.links?.length">
            已关联人物「{{
              title(draft.links[0])
            }}」。请记录原句、人物依据和需要核对的地方。
          </p>
          <label v-else-if="!shelf"
            >记录类型<select
              v-model="draft.kind"
              @change="
                Object.assign(draft, {
                  parent: '',
                  viewer: '',
                  subject: '',
                  source: '',
                  due: '',
                })
              "
            >
              <option
                v-for="k in sections[section].kinds.filter((k) => k != 'novel')"
                :value="k"
              >
                {{ types[k] }}
              </option>
            </select></label
          >
          <label
            >{{ shelf ? "书名" : "标题"
            }}<input
              id="newtitle"
              v-model="draft.title"
              required
              maxlength="160"
              :placeholder="shelf ? '为你的故事起个名字' : '请输入标题'"
          /></label>
          <template v-if="shelf"
            ><div class="row">
              <label
                >题材<input
                  v-model="draft.fields.题材"
                  placeholder="如悬疑、奇幻" /></label
              ><label
                >目标章节<input
                  v-model="draft.fields.目标章节"
                  placeholder="如 1000"
              /></label></div
          ></template>
          <MemoryFields
            v-if="!shelf"
            :entry="draft"
            :chapters="chapters"
            :active="active"
            :types="types"
          />
          <label v-if="parents(draft.kind).length"
            >所属目录<select v-model="draft.parent">
              <option value="">顶层</option>
              <option v-for="r in parents(draft.kind)" :value="r.id">
                {{ r.title }}
              </option>
            </select></label
          >
          <label
            >{{ shelf ? "故事简介" : "内容"
            }}<textarea
              rows="4"
              v-model="draft.body"
              placeholder="可稍后填写"
            />
          </label>
          <div class="row">
            <i /><button type="button" @click="modal = ''">取消</button
            ><button class="primary" :disabled="busy || !draft.title.trim()">
              创建{{ shelf ? "作品" : types[draft.kind] }}
            </button>
          </div>
        </form>
        <template v-if="modal === 'audit' && auditResult">
          <h2>记忆核查</h2>
          <p>检查来源、原文短引、角色归属、状态断点和待复核的摘要。</p>
          <p>修订 {{ auditRev }} · {{ auditResult.total }} 条待确认</p>
          <button
            class="hit"
            v-for="x in auditResult.items"
            @click="select(x.id)"
          >
            <b>{{ x.title }}</b>
            <p>{{ x.reasons.join(" · ") }}</p>
          </button>
          <button
            v-if="auditResult.total > auditResult.items.length"
            @click="auditMemory(true)"
          >
            查看更多
          </button>
        </template>
        <template v-if="modal === 'search'"
          ><h2>全书搜索</h2>
          <form class="row" @submit.prevent="search()">
            <input
              id="query"
              v-model="key"
              placeholder="搜索原文、人物、事件与设定"
            /><button class="primary" :disabled="searching">
              {{ searching ? "搜索中…" : "搜索" }}
            </button>
          </form>
          <div class="row">
            <button
              :aria-pressed="!hybrid"
              :class="{ pale: !hybrid }"
              @click="
                hybrid = false;
                search();
              "
            >
              全文
            </button>
            <button
              :aria-pressed="hybrid"
              :class="{ pale: hybrid }"
              @click="
                hybrid = true;
                search();
              "
            >
              混合检索
            </button>
            <i />
            <p>{{ searchMode }} · {{ total }} 条</p>
          </div>
          <template v-if="hybrid">
            <p v-if="queryWarning">{{ queryWarning }}</p>
            <div class="row">
              <button
                v-if="!indexing"
                :disabled="searching"
                class="pale"
                @click="buildIndex()"
              >
                补全语义索引
              </button>
              <button v-else @click="stopIndex = true" :disabled="stopIndex">
                {{ stopIndex ? "即将暂停" : "本批完成后暂停" }}
              </button>
              <p>{{ indexProgress }}</p>
            </div>
          </template>
          <button v-for="h in hits" class="hit" @click="select(h.id)">
            <b>{{ types[h.kind] }} · {{ h.title }}</b>
            <small
              >v{{ h.version }} {{ h.hit_type }}
              {{ h.review ? "待复核" : "" }}</small
            >
            <p>{{ h.snippet }}</p></button
          ><button v-if="hits.length < total" @click="search(true)">
            更多结果
          </button></template
        >
        <template v-if="modal === 'history' && doc && past"
          ><h2>版本对比</h2>
          <select
            :value="past.version"
            @change="
              (e) => compare(Number((e.target as HTMLSelectElement).value))
            "
          >
            <option v-for="x in versions" :value="x.version">
              v{{ x.version }}　{{ x.actor }} · {{ date(x.modified) }}　{{
                x.title
              }}
            </option>
          </select>
          <p>
            v{{ past.version }} → v{{ doc.version }}　<del>删除</del>　<ins
              >新增</ins
            >
          </p>
          <pre
            v-if="diffs.length"
          ><component v-for="p in diffs" :is="p.added?'ins':p.removed?'del':'span'">{{p.value}}</component></pre>
          <pre v-else>{{ past.body || "无正文" }}</pre>
          <details>
            <summary>该版摘要与字段</summary>
            <pre
              >{{ past.summary }}
{{ past.fields }}</pre>
          </details>
          <button
            class="primary"
            @click="restore"
            :disabled="doc.locked || doc.version === past.version"
          >
            <RotateCcw />恢复为新版本
          </button></template
        >
        <template v-if="modal === 'data'"
          ><h2>备份与导出</h2>
          <div class="row">
            <button class="primary" @click="backup"><Database />完整备份</button
            ><button @click="showFiles"><FolderOpen />打开作品目录</button>
          </div>
          <h4>从备份恢复为独立副本</h4>
          <button v-for="f in files" class="record" @click="recover(f)">
            <RotateCcw />{{ date(Number(f.split("-")[0])) }} ·
            {{ f.includes("auto") ? "自动" : "手动" }}
          </button>
          <h4>导出正文</h4>
          <select v-model="exportKind">
            <option value="txt">纯文本 TXT</option>
            <option value="md">Markdown</option>
          </select>
          <label class="row" v-if="doc?.kind === 'chapter'"
            ><input type="checkbox" v-model="single" />仅当前章节</label
          ><label class="row"
            ><input type="checkbox" v-model="onlyFinal" />仅已定稿章节</label
          >
          <button class="primary" @click="exportText">
            <Download />导出并打开目录
          </button></template
        >
        <template v-if="modal === 'conflict' && external && doc"
          ><h2>作品库已有更新</h2>
          <p>你的草稿仍在本机。请比较两份内容，选择继续编辑的版本。</p>
          <div class="columns">
            <div v-for="x in [doc, external]">
              <h4>{{ x === doc ? "我的草稿" : "作品库" }} · {{ x.title }}</h4>
              <pre
                >{{ x.body }}
{{ x.summary }}
{{ x.fields }}</pre>
            </div>
          </div>
          <div class="row">
            <button @click="resolve(false)">放弃草稿，采用库中版本</button
            ><button
              class="primary"
              v-if="!external.locked && !external.archived"
              @click="resolve(true)"
            >
              保留草稿继续编辑
            </button>
          </div></template
        >
        <template v-if="modal === 'archive'"
          ><h2>确认归档</h2>
          <p>归档后可恢复。直接与间接关联共 {{ impactTotal }} 条。</p>
          <p v-for="x in impact">{{ x.title }} · {{ x.depth }} 层</p>
          <button
            v-if="impactTotal > impact.length"
            @click="openMemory('impact')"
          >
            查看全部影响
          </button>
          <button @click="archiveNow" class="primary">
            确认归档
          </button></template
        >
        <template v-if="modal === 'help'"
          ><h2>使用 Novel Studio</h2>
          <h4>01　建立作品</h4>
          <p>
            新建作品后，在大纲里添加卷、剧情单元和章节。也可以直接新建章节，稍后在详情中选择所属目录。
          </p>
          <h4>02　编辑与关联</h4>
          <p>
            ⌘S 保存到作品库，⌘F 搜索。正文停写约 12
            秒后自动保存。右侧“关联”记录来源与人物，“管理”提供锁定、归档与历史状态。
          </p>
          <h4>03　记忆与视角</h4>
          <p>
            在“剧情”添加事件，选择变化主体和来源章节，记录属性变化。人物栏的“角色认知”单独保存角色知道的事，“读者已知”只记录正文已揭露的内容。点击“记忆”核对章首创作材料，在“管理”中查看世界状态或修改影响。
          </p>
          <h4>04　与 Codex 续写</h4>
          <p>
            在本工程的 Codex
            对话中指定书名与范围。例如“读取《书名》的现有设定，设计三种走向，先别保存”。确认后可要求保存为大纲或续写工作稿。
          </p>
          <p>
            应用只在本机保存数据。交给 Codex
            的内容可能由模型服务处理。请定期把完整备份复制到独立位置。
          </p></template
        >
      </article>
    </div>
    <div
      v-if="notice || error"
      class="toast"
      :class="{ err: error }"
      @click="
        error = '';
        notice = '';
      "
    >
      {{ error || notice }}　×
    </div>
  </div>
</template>

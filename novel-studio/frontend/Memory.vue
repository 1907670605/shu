<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  BookOpen,
  ChevronRight,
  CornerDownRight,
  ShieldAlert,
} from "lucide-vue-next";

type Doc = Record<string, any>;
const props = defineProps<{
  mode: "snapshot" | "context" | "impact";
  chapters: Doc[];
  active: Doc[];
  current: Doc;
  types: Record<string, string>;
  dirty: boolean;
  title: (id: string) => string;
  api: (name: string, args: Doc) => Promise<any>;
}>();
const emit = defineEmits<{ open: [id: string] }>();
const reader = ref("");
const chapter = ref(
  (
    props.chapters.find((x) => x.id === props.current.id) ||
    props.chapters.find((x) => x.id === props.current.source) ||
    props.chapters.at(-1)
  )?.id || "",
);
const boundary = ref("end");
const subject = ref("");
const stateEntities = computed(() =>
  props.active.filter((r) =>
    [
      "character",
      "item",
      "faction",
      "location",
      "relation",
      "skill",
      "rule",
    ].includes(r.kind),
  ),
);
const viaText: Record<string, string> = {
  source: "来源章节",
  parent: "所属目录",
  subject: "变化主体",
  viewer: "角色认知",
  due: "到期章节",
  links: "前置关联",
};
const budget = ref(24000);
const count = ref(3);
const loading = ref(false);
const failed = ref("");
const result = ref<Doc>();
const revision = ref<number>();
const people = computed(() =>
  props.active.filter((r) => r.kind === "character"),
);
const rows = computed(() =>
  props.mode === "impact" ? result.value : result.value?.history,
);
const byGroup = computed(() => {
  const categories = new Map<string, Doc[]>();
  for (const item of result.value?.materials || []) {
    if (!categories.has(item.group)) categories.set(item.group, []);
    categories.get(item.group)!.push(item);
  }
  return [...categories];
});
const budgetLabel = computed(() =>
  reader.value === ""
    ? "作者可查看规划、角色认知与保密信息。"
    : reader.value === "reader"
      ? "仅列出本章开始前的读者已知信息与前文。"
      : "仅列出本章开始前记录在该角色名下的认知。",
);
let sequence = 0;
async function fetchMemory(more = false) {
  const token = ++sequence;
  failed.value = "";
  if (!more) result.value = undefined;
  if (props.mode !== "impact" && !chapter.value) return;
  const paging = {
    limit: 60,
    offset: more ? rows.value?.items?.length || 0 : 0,
    ...(more ? { at_rev: revision.value } : {}),
  };
  loading.value = true;
  try {
    const raw =
      props.mode === "snapshot"
        ? await props.api("get_world_snapshot", {
            chapter_id: chapter.value,
            boundary: boundary.value,
            ...(subject.value ? { id: subject.value } : {}),
            ...paging,
          })
        : props.mode === "impact"
          ? await props.api("analyze_change_impact", {
              id: props.current.id,
              ...paging,
            })
          : await props.api("get_writing_context", {
              chapter_id: chapter.value,
              budget_chars: budget.value,
              recent_count: count.value,
              ...(reader.value ? { viewer_id: reader.value } : {}),
            });
    if (token !== sequence) return;
    if (more) {
      const items =
        props.mode === "impact" ? raw.data.items : raw.data.history.items;
      rows.value!.items.push(...items);
    } else {
      result.value = raw.data;
      revision.value = raw.book_rev;
    }
  } catch (e) {
    if (token === sequence) failed.value = String(e);
  } finally {
    if (token === sequence) loading.value = false;
  }
}
watch(
  [chapter, boundary, subject, reader, budget, count],
  () => fetchMemory(),
  {
    immediate: true,
    flush: "sync",
  },
);
</script>
<template>
  <div class="memory">
    <h2>
      {{
        mode === "context"
          ? "创作上下文"
          : mode === "snapshot"
            ? "世界状态"
            : "修改影响"
      }}
    </h2>
    <p v-if="dirty" class="warning">
      当前有未提交的草稿。此处只读取作品库中已保存的版本。
    </p>
    <div v-if="mode !== 'impact'" class="row controls">
      <label
        >章节<select v-model="chapter" aria-label="选择章节">
          <option v-for="(c, i) in chapters" :key="c.id" :value="c.id">
            {{ i + 1 }} · {{ c.title }}
          </option>
        </select></label
      >
      <label v-if="mode === 'snapshot'"
        >查询时点<select aria-label="查询时点" v-model="boundary">
          <option value="start">章首</option>
          <option value="end">章末</option>
        </select></label
      >
      <label v-if="mode === 'snapshot'"
        >回查对象<select aria-label="回查对象" v-model="subject">
          <option value="">全部</option>
          <option v-for="r in stateEntities" :key="r.id" :value="r.id">
            {{ types[r.kind] }} · {{ r.title }}
          </option>
        </select></label
      >
      <template v-else>
        <label
          >视角<select v-model="reader" aria-label="预览视角">
            <option value="">作者</option>
            <option value="reader">读者</option>
            <option v-for="p in people" :key="p.id" :value="p.id">
              人物 · {{ p.title }}
            </option>
          </select></label
        >
        <label
          >前文<select v-model="count" aria-label="前文章数">
            <option v-for="n in [0, 1, 2, 3, 5, 10]" :value="n">
              {{ n }} 章
            </option>
          </select></label
        >
        <label
          >字符预算<select v-model="budget" aria-label="字符预算">
            <option v-for="n in [4000, 12000, 24000, 48000, 80000]" :value="n">
              {{ n.toLocaleString() }}
            </option>
          </select></label
        >
      </template>
    </div>
    <p v-if="mode === 'context'" class="scope">{{ budgetLabel }}</p>
    <p v-if="failed" class="warning">
      {{ failed }} <button @click="fetchMemory()">重新读取</button>
    </p>
    <div v-if="loading && !result" class="empty">正在读取作品库…</div>
    <template v-if="result">
      <template v-if="mode === 'context'">
        <div class="progress">
          <span
            :style="{
              width:
                Math.min(100, (100 * (result.used_chars || 0)) / budget) + '%',
            }"
          />
        </div>
        <p class="row">
          <b>{{ result.materials.length }} 条材料</b><i />{{
            (result.used_chars || 0).toLocaleString()
          }}
          / {{ budget.toLocaleString() }} 字符 · 修订 {{ revision }}
        </p>
        <p v-if="!result.complete_for_required" class="warning">
          <ShieldAlert /> 关键材料不完整。请扩大字符预算，核对待复核项后再续写。
        </p>
        <template v-if="!reader">
          <details
            v-for="bucket in [
              { name: '缺少的必要材料', ids: result.omitted_required },
              { name: '需要复核', ids: result.review_required },
              {
                name: '未纳入本次预览',
                ids: result.omitted,
                total: result.omitted_total,
              },
            ].filter((x) => x.ids?.length)"
            :key="bucket.name"
          >
            <summary>
              {{ bucket.name }} · {{ bucket.total ?? bucket.ids.length }}
            </summary>
            <button
              v-for="id in bucket.ids.slice(0, 60)"
              :key="id"
              class="record"
              @click="emit('open', id)"
            >
              {{ title(id) }}
            </button>
            <small v-if="bucket.ids.length > 60">此处展示前 60 条。</small>
          </details>
        </template>
        <section v-for="[group, items] in byGroup" :key="group">
          <h4>{{ group }} · {{ items.length }}</h4>
          <details v-for="{ record, required } in items" :key="record.id">
            <summary>
              <span>{{ record.title }}</span>
              <small>{{ types[record.kind] }} · v{{ record.version }}</small
              ><span class="badge" v-if="required">必读</span>
            </summary>
            <p v-if="record.summary">{{ record.summary }}</p>
            <pre v-if="record.body">{{ record.body }}</pre>
            <div v-for="(v, k) in record.fields" :key="k" class="kv">
              <small>{{ k }}</small>{{ v }}
            </div>
            <p v-if="record.excerpt">“{{ record.excerpt }}”</p>
            <button
              v-if="!reader"
              @click="emit('open', record.id)"
              class="pale"
            >
              <BookOpen />打开记录
            </button>
          </details>
        </section>
        <div class="empty" v-if="!result.materials.length">
          此时点没有可用材料
        </div>
      </template>
      <template v-if="mode === 'snapshot'">
        <p>按已记录的变化回放。遇到来源失效或前值不符，可点开原记录核查。</p>
        <template v-if="result.issues?.length">
          <h4>待核对 · {{ result.issues.length }}</h4>
          <button
            v-for="item in result.issues"
            :key="item.id"
            class="record warning"
            @click="emit('open', item.id)"
          >
            <ShieldAlert />{{ title(item.id) }} · {{ item.reason }}
          </button>
        </template>
        <h4>属性状态 · {{ Object.keys(result.state).length }}</h4>
        <button
          class="record state"
          v-for="(v, k) in result.state as Record<string, Doc>"
          :key="k"
          @click="emit('open', v.record || v.source)"
        >
          <span>{{ title(String(k).split(" / ")[0]) }}</span><small>{{
            String(k).split(" / ").slice(1).join(" / ")
          }}</small
          ><b>{{ v.unknown ? "待复核" : v.value }}</b
          ><ChevronRight />
        </button>
        <p v-if="!Object.keys(result.state).length">
          在事件或事实里选择变化主体与来源章节，填写属性和新值后即可回查。
        </p>
        <h4>历史记录 · {{ result.history.total }}</h4>
        <button
          class="record"
          v-for="x in result.history.items"
          :key="x.id"
          @click="emit('open', x.id)"
        >
          <small>{{ title(x.source) }}</small><span>{{ x.title }}</span
          ><span v-if="x.review" class="badge">待复核</span>
        </button>
      </template>
      <template v-if="mode === 'impact'">
        <div class="row">
          <strong>{{ current.title }}</strong><i /><span class="badge"
            >{{ result.total }} 条关联记录</span
          >
        </div>
        <p>
          沿来源、上下级和关联关系查找后续记录。路径表示可能受到影响，需要结合正文核实。
        </p>
        <div class="empty" v-if="!result.total">暂无已记录的依赖关系</div>
        <button
          v-for="r in result.items"
          :key="r.id"
          class="hit"
          @click="emit('open', r.id)"
        >
          <div class="row">
            <b>{{ r.title }}</b><small
              >{{ types[r.kind] }} · {{ viaText[r.via] }}</small
            ><i /><span class="badge">{{
              r.depth === 1 ? "直接关联" : "间接 · " + r.depth + " 层"
            }}</span>
          </div>
          <p class="path" v-if="r.path?.length">
            <CornerDownRight />{{ r.path.map(title).join(" → ") }}
          </p>
        </button>
      </template>
      <button
        v-if="!failed && rows?.items?.length < rows?.total"
        class="wide pale"
        @click="fetchMemory(true)"
        :disabled="loading"
      >
        {{ loading ? "读取中…" : "查看更多" }}
      </button>
    </template>
  </div>
</template>
<style scoped>
.memory {
  overflow-wrap: anywhere;
}
.controls label {
  min-width: 0;
  margin-bottom: 0;
}
.controls label:first-child {
  flex: 2;
}
.controls label:nth-child(2) {
  flex: 1.6;
}
.controls label:last-child {
  flex: 1.2;
}
.progress {
  height: 4px;
  background: var(--line);
  border-radius: 3px;
  overflow: hidden;
}
.progress span {
  display: block;
  height: 100%;
  background: var(--blue, var(--ink));
}
.progress + p {
  margin-top: 5px;
}
small {
  color: var(--muted);
  font-size: 12px;
  font-weight: 400;
}
details,
.state {
  border-bottom: 1px solid var(--line);
  padding: 10px 3px;
}
summary {
  cursor: pointer;
  font-size: 14px;
}
summary small,
.badge {
  margin-left: 8px;
}
section {
  margin: 18px 0;
}
section h4 {
  font-size: 13px;
  color: var(--ink);
  font-weight: 600;
}
details[open] {
  padding-bottom: 12px;
}
details[open] summary {
  margin-bottom: 10px;
}
.kv {
  display: flex;
  gap: 10px;
  font-size: 13px;
  line-height: 1.8;
}
.kv small {
  flex: none;
  min-width: 5em;
}
.state {
  display: grid;
  grid-template-columns: 1fr 1fr 1fr 24px;
}
.path svg,
.warning svg {
  vertical-align: middle;
  margin-right: 6px;
}
.hit p {
  white-space: normal;
}
</style>

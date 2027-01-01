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
  mode: "snapshot" | "context" | "impact" | "behavior" | "review";
  chapters: Doc[];
  active: Doc[];
  current: Doc;
  types: Record<string, string>;
  dirty: boolean;
  title: (id: string) => string;
  api: (name: string, args: Doc) => Promise<any>;
}>();
const emit = defineEmits<{
  open: [id: string];
  issue: [chapterId: string, personId: string];
}>();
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
  props.active.filter(
    (r) => r.kind === "character" && !["废弃", "取消"].includes(r.status),
  ),
);
const person = ref(
  props.mode === "behavior"
    ? people.value.find(
        (r) => r.id === props.current.id || r.id === props.current.subject,
      )?.id ||
        people.value[0]?.id ||
        ""
    : "",
);
const query = ref("");
const keyword = ref("");
const usingDraft = computed(
  () =>
    props.mode === "review" &&
    props.dirty &&
    chapter.value === props.current.id,
);
const materialMode = computed(
  () => props.mode === "context" || props.mode === "review",
);
const rows = computed(() =>
  ["impact", "behavior"].includes(props.mode)
    ? result.value
    : result.value?.history,
);
const byGroup = computed(() => {
  const categories = new Map<string, Doc[]>();
  for (const item of result.value?.materials || []) {
    if (!categories.has(item.group)) categories.set(item.group, []);
    categories.get(item.group)!.push(item);
  }
  const groups = [...categories];
  if (props.mode === "review") {
    const priority = [
      "人物档案与行事分寸",
      "章首状态",
      "章前人物关系",
      "人物以往选择",
      "相关人物认知",
    ];
    groups.sort(
      ([a], [b]) =>
        (priority.includes(a) ? priority.indexOf(a) : 10) -
        (priority.includes(b) ? priority.indexOf(b) : 10),
    );
  }
  return groups;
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
  if (props.mode === "behavior" && !person.value) return;
  const paging = {
    limit: 60,
    offset: more ? rows.value?.items?.length || 0 : 0,
    ...(more ? { at_rev: revision.value } : {}),
  };
  loading.value = true;
  try {
    const raw =
      props.mode === "behavior"
        ? await props.api("get_character_history", {
            chapter_id: chapter.value,
            id: person.value,
            query: keyword.value,
            ...paging,
          })
        : props.mode === "snapshot"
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
            : await props.api(
                props.mode === "review"
                  ? "review_character_consistency"
                  : "get_writing_context",
                {
                  chapter_id: chapter.value,
                  budget_chars: budget.value,
                  ...(props.mode === "context"
                    ? { recent_count: count.value }
                    : {}),
                  ...(usingDraft.value ? { draft: props.current.body } : {}),
                  ...(!reader.value && person.value
                    ? { character_ids: [person.value] }
                    : {}),
                  ...(reader.value ? { viewer_id: reader.value } : {}),
                },
              );
    if (token !== sequence) return;
    if (more) {
      const items =
        props.mode === "snapshot" ? raw.data.history.items : raw.data.items;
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
  [chapter, boundary, subject, reader, budget, count, person, keyword],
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
        mode === "behavior"
          ? "回查人物行为"
          : mode === "review"
            ? "人物一致性复核"
            : mode === "context"
              ? "创作上下文"
              : mode === "snapshot"
                ? "世界状态"
                : "修改影响"
      }}
    </h2>
    <p v-if="dirty" class="warning">
      {{
        usingDraft
          ? "正在复核编辑区的正文。人物、关联和规划取自已保存版本。"
          : "当前有未提交的草稿。此处只读取作品库中已保存的版本。"
      }}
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
      <template v-if="materialMode">
        <label v-if="mode === 'context'"
          >视角<select v-model="reader" aria-label="预览视角">
            <option value="">作者</option>
            <option value="reader">读者</option>
            <option v-for="p in people" :key="p.id" :value="p.id">
              人物 · {{ p.title }}
            </option>
          </select></label
        >
        <label v-if="mode === 'context'"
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
      <label v-if="mode === 'behavior' || mode === 'review'">
        {{ mode === "behavior" ? "人物" : "补充人物" }}
        <select v-model="person" aria-label="选择核查人物">
          <option v-if="mode === 'review'" value="">自动识别</option>
          <option v-for="p in people" :key="p.id" :value="p.id">
            {{ p.title }}
          </option>
        </select>
      </label>
    </div>
    <template v-if="mode === 'behavior'">
      <p>只看所选章节开始前的记录。仅关联的事件需回到原文确认谁做了决定。</p>
      <form class="row" @submit.prevent="keyword = query.trim()">
        <input
          v-model="query"
          placeholder="按情境、标签或行为检索，留空看最近记录"
          aria-label="检索行为"
        />
        <button type="submit" class="pale">检索</button>
      </form>
      <p v-if="!people.length">请先建立人物档案。</p>
    </template>
    <p v-if="mode === 'review'">
      对照行为原则、当前处境与以往选择，核对谁付出、谁受益、破例是否有铺垫。关键词仅帮助定位，仍需通读原文判断。
    </p>
    <p v-if="mode === 'context'" class="scope">{{ budgetLabel }}</p>
    <p v-if="failed" class="warning">
      {{ failed }} <button @click="fetchMemory()">重新读取</button>
    </p>
    <div v-if="loading && !result" class="empty">正在读取作品库…</div>
    <template v-if="result">
      <template v-if="mode === 'behavior'">
        <h4>{{ keyword || "近期行为" }} · {{ result.total }} 条</h4>
        <p v-if="result.excluded_unverified">
          另有 {{ result.excluded_unverified }} 条待核实记录未列入。
        </p>
        <p v-if="!result.total">
          暂无可用记录。可更换检索词，或在事件中补充行动主体、情境、行为和来源章节。
        </p>
        <details v-for="r in result.items" :key="r.id">
          <summary>
            {{ r.title }}
            <small
              >第 {{ r.chapter_number }} 章 · {{ title(r.source) }} ·
              {{ r.attribution }}</small
            >
          </summary>
          <div v-for="(v, k) in r.fields" :key="k" class="kv">
            <small>{{ k }}</small>{{ v }}
          </div>
          <p v-if="r.body">{{ r.body }}</p>
          <p v-if="r.excerpt">“{{ r.excerpt }}”</p>
          <button class="pale" @click="emit('open', r.id)">打开记录</button>
          <button @click="emit('open', r.source)">回到原章</button>
        </details>
      </template>
      <template v-if="materialMode">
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
          <p v-if="mode === 'review'">
            {{ result.draft_source }} · {{ result.character_count }} 位候选人物
            · {{ result.assessment }}
          </p>
          <p v-if="!result.character_count">
            未识别到人物。可在章节或场景详情中添加出场人物。
          </p>
          <p v-if="result.ambiguous_names" class="warning">
            发现 {{ result.ambiguous_names }} 个重名或共用称呼，请核对人物关联。
          </p>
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
          <details
            v-for="{ record, required } in items"
            :key="record.id"
            :open="!!record.check"
          >
            <summary>
              <span>{{ record.title }}</span>
              <small>{{ types[record.kind] }} · v{{ record.version }}</small
              ><span class="badge" v-if="required">必读</span>
            </summary>
            <p v-if="record.selected_by">
              {{ record.selected_by }} · 开篇设定以后续有效变化为准
            </p>
            <p v-if="record.subject || record.viewer || record.source">
              {{
                record.subject
                  ? title(record.subject)
                  : record.viewer
                    ? title(record.viewer)
                    : ""
              }}
              <button
                v-if="record.source && !reader"
                @click="emit('open', record.source)"
              >
                来源 · {{ title(record.source) }} v{{ record.source_version }}
              </button>
            </p>
            <p v-if="record.summary">{{ record.summary }}</p>
            <pre v-if="record.body">{{ record.body }}</pre>
            <div v-for="(v, k) in record.fields" :key="k" class="kv">
              <small>{{ k }}</small>{{ v }}
            </div>
            <p v-if="record.excerpt">“{{ record.excerpt }}”</p>
            <div v-if="record.check" class="check">
              <strong
                >已有行为 {{ record.check.history_count }} 条 · 复核词命中
                {{ record.check.match_count }} 处</strong
              >
              <p v-for="pattern in record.check.repeated" :key="pattern.tag">
                「{{ pattern.tag }}」在此前
                {{ pattern.chapters }} 章的行为标签中出现
              </p>
              <p v-for="prompt in record.check.prompts" :key="prompt">
                {{ prompt }}
              </p>
              <p v-for="(hit, i) in record.check.matches" :key="i">
                <small>第 {{ hit.position }} 字 · {{ hit.term }}</small
                >　{{ hit.excerpt }}
              </p>
              <small
                v-if="record.check.match_count > record.check.matches.length"
                >仅显示前 {{ record.check.matches.length }} 处。</small
              >
            </div>
            <button
              v-if="!reader"
              @click="emit('open', record.id)"
              class="pale"
            >
              <BookOpen />打开记录
            </button>
            <button
              v-if="record.check"
              :disabled="dirty"
              @click="emit('issue', chapter, record.id)"
            >
              记录待查问题
            </button>
            <small v-if="record.check && dirty">保存草稿后可关联问题。</small>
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
.check {
  margin: 12px 0;
  padding: 4px 12px;
  border-left: 3px solid var(--ink);
  font-size: 13px;
}
.check p {
  font-size: 13px;
  line-height: 1.65;
}
.controls label select {
  max-width: 100%;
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

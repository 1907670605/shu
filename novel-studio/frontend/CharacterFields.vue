<script setup lang="ts">
import { computed, ref } from "vue";
import { X } from "lucide-vue-next";
import groups from "./character.json";
type Doc = Record<string, any>;
const props = defineProps<{ entry: Doc; active: Doc[] }>();
const search = ref("");
const people = computed(() =>
  props.active.filter(
    (r) => r.kind === "character" && !["取消", "废弃"].includes(r.status),
  ),
);
const selected = computed(() =>
  people.value.filter((r) => props.entry.links.includes(r.id)),
);
const matches = computed(() =>
  people.value.filter(
    (r) =>
      !props.entry.links.includes(r.id) &&
      r.title.includes(search.value.trim()),
  ),
);
function add(event: Event) {
  const select = event.target as HTMLSelectElement;
  if (select.value) props.entry.links.push(select.value);
  search.value = "";
  select.value = "";
}
</script>
<template>
  <template v-if="entry.kind === 'character'">
    <details
      v-for="(group, i) in groups"
      :key="group.title"
      :open="i === 0"
      class="profile"
    >
      <summary>{{ group.title }}</summary>
      <p>{{ group.hint }}</p>
      <label v-for="(hint, key) in group.fields" :key="key"
        >{{ key }}
        <input
          v-if="key === '人物定位'"
          v-model="entry.fields[key]"
          list="role-options"
          :placeholder="hint"
        />
        <textarea
          v-else
          v-model="entry.fields[key]"
          rows="2"
          :placeholder="hint"
        />
      </label>
    </details>
    <datalist id="role-options">
      <option>主角</option>
      <option>重要配角</option>
      <option>配角</option>
      <option>反派</option>
    </datalist>
    <p>别名用顿号分隔。下列补充资料保留在档案中，写前需按时间核实。</p>
  </template>
  <div v-else class="cast">
    <label
      >{{ entry.kind === "relation" ? "关系人物" : "出场人物" }}
      <input
        v-if="people.length > 20"
        v-model="search"
        placeholder="按人物名筛选"
      />
      <select @change="add" aria-label="添加人物关联">
        <option value="">
          {{
            matches.length
              ? "选择人物…"
              : people.length
                ? "没有其他匹配人物"
                : "请先建立人物档案"
          }}
        </option>
        <option v-for="r in matches.slice(0, 100)" :value="r.id" :key="r.id">
          {{ r.title }}
        </option>
      </select>
    </label>
    <button
      v-for="r in selected"
      :key="r.id"
      class="pale"
      :aria-label="'移除人物关联 ' + r.title"
      @click="entry.links = entry.links.filter((id: string) => id !== r.id)"
    >
      {{ r.title }} <X />
    </button>
    <p v-if="matches.length > 100">显示前 100 人，可输入名称筛选。</p>
    <p v-if="entry.kind !== 'relation'">
      保存后优先载入已关联人物。按名称推测的人物只在写前预览中显示。
    </p>
  </div>
</template>
<style scoped>
.profile {
  border-bottom: 1px solid var(--line);
  padding: 11px 0;
}
summary {
  cursor: pointer;
  color: var(--ink);
  font-weight: 600;
  font-size: 13px;
}
p {
  font-size: 12px;
  color: var(--muted);
  line-height: 1.65;
  margin: 9px 0 14px;
}
.cast label {
  margin-bottom: 6px;
}
.cast button {
  margin: 0 5px 5px 0;
  max-width: 100%;
  overflow-wrap: anywhere;
}
.cast svg {
  width: 13px;
  flex: none;
}
</style>

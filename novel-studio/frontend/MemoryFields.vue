<script setup lang="ts">
import { computed } from "vue";
type Doc = Record<string, any>;
const props = defineProps<{
  entry: Doc;
  chapters: Doc[];
  active: Doc[];
  types: Record<string, string>;
}>();
const stateKinds = [
  "character",
  "item",
  "location",
  "faction",
  "skill",
  "relation",
  "rule",
];
const isState = computed(() => ["fact", "event"].includes(props.entry.kind));
const isDue = computed(() =>
  ["foreshadowing", "task"].includes(props.entry.kind),
);
const needsSource = computed(
  () =>
    isState.value ||
    [
      "knowledge",
      "reveal",
      "foreshadowing",
      "task",
      "relation",
      "issue",
    ].includes(props.entry.kind),
);
const hint = computed(() => {
  switch (props.entry.kind) {
    case "knowledge":
      return "填写角色与获知章节后，此条才会出现在该角色的认知里。";
    case "reveal":
      return "从揭露章结束时起，此条加入读者已知信息。";
    case "task":
    case "foreshadowing":
      return "按章提醒。移动章节时，提醒会跟随该章。";
    case "event":
      return "记录选择时，主体选实际做决定的人。在下方填情境和行为，原文短引可在关联页补充。只有状态变化才需填写属性与变为。";
    case "relation":
      return "选择关系成立的章节。后续转变用事件或事实记录，主体选这段关系。";
    case "issue":
      return "关联待复核的章节和人物，写下原句、依据与处理建议。";
    case "fact":
      return "只改变所选主体的属性。参与者和前置事件可在“关联”中添加。";
    default:
      return "";
  }
});
</script>
<template>
  <div v-if="needsSource" class="memory-fields">
    <label v-if="isState"
      >{{ entry.kind === "event" ? "行动或变化主体" : "变化主体" }}
      <select v-model="entry.subject" aria-label="变化主体">
        <option value="">未指定主体</option>
        <option
          v-for="r in active.filter((r) => stateKinds.includes(r.kind))"
          :key="r.id"
          :value="r.id"
        >
          {{ types[r.kind] }} · {{ r.title }}
        </option>
      </select>
    </label>
    <label v-if="entry.kind === 'knowledge'"
      >知情角色
      <select v-model="entry.viewer" aria-label="知情角色">
        <option value="">仅作者可见</option>
        <option
          v-for="r in active.filter((r) => r.kind === 'character')"
          :key="r.id"
          :value="r.id"
        >
          {{ r.title }}
        </option>
      </select>
    </label>
    <label v-if="isDue"
      >{{ entry.kind === "foreshadowing" ? "计划回收章节" : "截止章节" }}
      <select v-model="entry.due" aria-label="到期章节">
        <option value="">未指定</option>
        <option v-for="(r, i) in chapters" :key="r.id" :value="r.id">
          {{ i + 1 }} · {{ r.title }}
        </option>
      </select>
    </label>
    <label
      >{{
        entry.kind === "knowledge"
          ? "获知章节"
          : entry.kind === "reveal"
            ? "揭露章节"
            : "来源章节"
      }}
      <select v-model="entry.source" aria-label="记忆来源章节">
        <option value="">未指定</option>
        <option v-for="(r, i) in chapters" :key="r.id" :value="r.id">
          {{ i + 1 }} · {{ r.title }}
        </option>
      </select>
    </label>
    <p>{{ hint }}</p>
  </div>
</template>
<style scoped>
.memory-fields {
  margin: 0 0 15px;
}
.memory-fields p {
  font-size: 12px;
  line-height: 1.6;
  margin: -6px 0 0;
}
</style>

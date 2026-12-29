<script setup lang="ts">
import { Sun, Moon, Monitor } from "lucide-vue-next";
import { ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
const mode = ref(localStorage.getItem("appearance") || "dark");
const system = window.matchMedia("(prefers-color-scheme: dark)");
function apply() {
  const dark = mode.value == "system" ? system.matches : mode.value == "dark";
  document.documentElement.dataset.theme = dark ? "dark" : "light";
  localStorage.setItem("appearance", mode.value);
  if ("__TAURI_INTERNALS__" in window)
    invoke("appearance", { mode: mode.value }).catch(() => {});
}
watch(mode, apply, { immediate: true });
system.addEventListener("change", apply);
</script>
<template>
  <label class="theme" title="界面主题"
    ><component
      :is="mode === 'dark' ? Moon : mode === 'light' ? Sun : Monitor"
    /><select v-model="mode" aria-label="界面主题">
      <option value="dark">暗色</option>
      <option value="light">浅色</option>
      <option value="system">跟随系统</option>
    </select></label
  >
</template>

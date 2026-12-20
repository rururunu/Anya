<script setup lang="ts">
import { nextTick, ref } from "vue";
import { useEventListener, useTimeoutFn } from "@vueuse/core";
import { Copy } from "@lucide/vue";
import { copyChatImage } from "@/services/chat/copyChatImage";
import { tr } from "@/services/i18n";
import { useSettingStore } from "@/stores/setting";

const settings = useSettingStore();
const menu = ref<HTMLButtonElement>();
const src = ref("");
const status = ref<"copied" | "copyFailed">();
const { start } = useTimeoutFn(() => (status.value = undefined), 1600, { immediate: false });

function close() {
  src.value = "";
}

useEventListener(document, "contextmenu", async (event) => {
  close();
  if (!(event.target instanceof Element)) return;
  const area = event.target.closest("[data-chat-image], .markdown-body img[data-image-source]");
  const image = area instanceof HTMLImageElement ? area : area?.querySelector("img");
  if (!image?.src) return;
  event.preventDefault();
  src.value = image.currentSrc || image.src;
  await nextTick();
  const button = menu.value;
  if (!button) return;
  button.style.left = Math.max(0, Math.min(event.clientX, innerWidth - button.offsetWidth)) + "px";
  button.style.top = Math.max(0, Math.min(event.clientY, innerHeight - button.offsetHeight)) + "px";
  button.focus({ preventScroll: true });
});
useEventListener(
  document,
  "pointerdown",
  (event) => {
    if (!menu.value?.contains(event.target as Node)) close();
  },
  true,
);
useEventListener(window, "blur", close);
useEventListener(window, "resize", close);
useEventListener(document, "scroll", close, true);

async function copy() {
  const source = src.value;
  close();
  try {
    await copyChatImage(source);
    status.value = "copied";
  } catch {
    status.value = "copyFailed";
  }
  start();
}
</script>

<template>
  <Teleport to="body">
    <button
      v-if="src"
      ref="menu"
      class="image-copy"
      type="button"
      data-no-drag
      @click="copy"
      @keydown.esc.stop.prevent="close"
      @blur="close"
    >
      <Copy :size="14" />
      {{ tr(settings.language, "copyImage") }}
    </button>
    <span v-if="status" class="image-copy feedback" role="status">
      {{ tr(settings.language, status) }}
    </span>
  </Teleport>
</template>

<style scoped>
.image-copy {
  position: fixed;
  z-index: 10000;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 9px 14px;
  border-radius: 9px;
  border: 1px solid var(--peek-border, #8884);
  background: var(--color-popover, var(--peek-bg, white));
  color: var(--color-popover-foreground, var(--peek-text, #222));
  box-shadow: 0 4px 18px #0002;
  font-size: 13px;
  white-space: nowrap;
  cursor: pointer;
}
button.image-copy:hover {
  box-shadow:
    0 4px 18px #0002,
    inset 0 0 0 30px #8882;
}
.feedback {
  bottom: 24px;
  left: 50%;
  transform: translateX(-50%);
  pointer-events: none;
}
</style>

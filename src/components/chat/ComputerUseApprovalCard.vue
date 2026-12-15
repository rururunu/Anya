<template>
  <section class="cua-card" :aria-labelledby="titleId">
    <p class="cua-status">
      <span class="cua-dot" aria-hidden="true" />
      {{ tr(language, "cuaWaiting") }}
    </p>
    <div class="cua-app">
      <span class="cua-icon" aria-hidden="true">
        <AppWindow :size="18" :stroke-width="1.75" />
      </span>
      <strong>{{ displayName }}</strong>
    </div>
    <div class="cua-title-row">
      <h3 :id="titleId">{{ question }}</h3>
      <span class="cua-risk">
        <CircleAlert :size="12" aria-hidden="true" />
        {{ tr(language, "cuaRisk") }}
      </span>
    </div>
    <p class="cua-detail">{{ detail }}</p>
    <footer class="cua-footer">
      <label v-if="appMode" class="cua-remember">
        <input v-model="remember" type="checkbox" :disabled="busy" />
        <span>{{ tr(language, "cuaRemember") }}</span>
      </label>
      <span v-else />
      <div class="cua-actions">
        <button type="button" class="cua-deny" :disabled="busy" @click="finish('deny')">
          {{ tr(language, "cuaDeny") }}
        </button>
        <button type="button" class="cua-allow" :disabled="busy" @click="allow">
          {{ tr(language, "cuaAllow") }}
        </button>
      </div>
    </footer>
    <p v-if="error" class="cua-error" role="alert">{{ error }}</p>
  </section>
</template>

<script setup lang="ts">
import { computed, ref, useId } from "vue";
import { AppWindow, CircleAlert } from "@lucide/vue";
import type { AskUserSession } from "@/composables/chat/useAskUserFlow";
import { computerUseAsk } from "@/services/chat/computerUseAsk";
import { tr } from "@/services/i18n";
import type { AppLanguage } from "@/types/setting";

const props = defineProps<{
  session: AskUserSession;
  language: AppLanguage;
  submitAnswer: (answer: string) => Promise<void>;
}>();

const titleId = useId();
const remember = ref(false);
const busy = ref(false);
const error = ref("");
const pending = computed(() => computerUseAsk(props.session));
const appMode = computed(() => pending.value?.mode !== "input");
const displayName = computed(() => {
  if (pending.value?.mode === "input") return tr(props.language, "cuaInputName");
  return pending.value?.name || tr(props.language, "cuaInputName");
});
const question = computed(() =>
  pending.value?.mode === "input"
    ? tr(props.language, "cuaInputQuestion")
    : tr(props.language, "cuaAppQuestion"),
);
const detail = computed(() =>
  pending.value?.mode === "input"
    ? tr(props.language, "cuaInputDetail")
    : tr(props.language, "cuaAppDetail"),
);

function allow() {
  void finish(appMode.value && remember.value ? "allow_always" : "allow");
}

async function finish(token: "allow" | "allow_always" | "deny") {
  if (busy.value || !pending.value) return;
  busy.value = true;
  error.value = "";
  const answer = JSON.stringify({
    skipped: false,
    answers: [
      {
        question: displayName.value,
        kind: pending.value.mode === "input" ? "computer_use_input" : "computer_use_app",
        selected: [token],
      },
    ],
  });
  try {
    await props.submitAnswer(answer);
  } catch (cause) {
    busy.value = false;
    error.value = tr(props.language, "askSubmitFailed", { error: String(cause) });
  }
}
</script>

<style scoped>
.cua-card {
  box-sizing: border-box;
  margin: 8px 0 12px;
  padding: 14px 16px 12px;
  border: 1px solid color-mix(in srgb, #e7b15a 70%, var(--peek-text) 10%);
  border-radius: 16px;
  background: var(--peek-surface, #fff);
  color: var(--peek-text);
}
.cua-status {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0;
  color: #d4880f;
  font-size: 13px;
  line-height: 18px;
}
.cua-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: #f5a524;
}
.cua-app {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: 12px;
}
.cua-icon {
  display: grid;
  place-items: center;
  width: 36px;
  height: 36px;
  border: 1px solid color-mix(in srgb, var(--peek-text) 12%, transparent);
  border-radius: 10px;
  background: color-mix(in srgb, var(--peek-text) 4%, var(--peek-surface, #fff));
}
.cua-app strong {
  font-size: 15px;
  font-weight: 650;
}
.cua-title-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin-top: 12px;
}
.cua-title-row h3 {
  margin: 0;
  font-size: 15px;
  font-weight: 700;
  line-height: 22px;
}
.cua-risk {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 2px 8px;
  border-radius: 999px;
  background: color-mix(in srgb, #f5a524 18%, transparent);
  color: #c47d0e;
  font-size: 12px;
  line-height: 18px;
}
.cua-detail {
  margin: 8px 0 0;
  color: var(--peek-muted, color-mix(in srgb, var(--peek-text) 62%, transparent));
  font-size: 13px;
  line-height: 20px;
}
.cua-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-top: 14px;
}
.cua-remember {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  color: var(--peek-muted, color-mix(in srgb, var(--peek-text) 72%, transparent));
  font-size: 13px;
}
.cua-remember input {
  width: 15px;
  height: 15px;
  margin: 0;
}
.cua-actions {
  display: flex;
  gap: 8px;
  margin-left: auto;
}
.cua-deny,
.cua-allow {
  min-width: 72px;
  height: 34px;
  padding: 0 16px;
  border-radius: 10px;
  font-size: 14px;
  cursor: pointer;
}
.cua-deny {
  border: 1px solid color-mix(in srgb, var(--peek-text) 16%, transparent);
  background: var(--peek-surface, #fff);
  color: var(--peek-text);
}
.cua-allow {
  border: 0;
  background: var(--peek-text, #111);
  color: var(--peek-surface, #fff);
}
.cua-deny:disabled,
.cua-allow:disabled {
  opacity: 0.6;
  cursor: default;
}
.cua-error {
  margin: 8px 0 0;
  color: var(--peek-danger, #b42318);
  font-size: 12px;
}
</style>

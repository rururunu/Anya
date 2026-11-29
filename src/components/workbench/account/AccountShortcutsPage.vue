<script setup lang="ts">
import HotkeyRecordField from "@/components/settings/HotkeyRecordField.vue";
import { tr } from "@/services/i18n";
import { binding, shortcutActions, shortcutDefaults } from "@/services/settings/workbenchShortcuts";
import { useSettingStore } from "@/stores/setting";

const settings = useSettingStore();
const globalKeys = ["primaryHotkey", "secondaryHotkey"] as const;
</script>

<template>
  <section class="shortcut-manager">
    <h2>{{ tr(settings.language, "shell.profile.shortcuts") }}</h2>
    <h3>{{ tr(settings.language, "shell.shortcuts.global") }}</h3>
    <div
      v-for="key in globalKeys"
      :key="key"
      class="binding-row"
      role="group"
      :aria-labelledby="key"
    >
      <div>
        <strong :id="key">{{ tr(settings.language, `settings.fields.${key}.title`) }}</strong>
        <p>{{ tr(settings.language, `settings.fields.${key}.description`) }}</p>
      </div>
      <HotkeyRecordField
        :model-value="settings[key]"
        :setting-key="key"
        :enabled="settings[`${key}Enabled`]"
        :mode="key === 'primaryHotkey' ? 'double-modifier' : 'chord'"
        :default-value="key === 'primaryHotkey' ? 'Alt' : 'Ctrl+Alt+Space'"
      />
    </div>
    <h3>{{ tr(settings.language, "shell.shortcuts.workbench") }}</h3>
    <div
      v-for="action in shortcutActions"
      :key="action"
      class="binding-row"
      role="group"
      :aria-labelledby="'shortcut-' + action"
    >
      <strong :id="'shortcut-' + action">
        {{ tr(settings.language, `shell.shortcuts.${action}`) }}
      </strong>
      <HotkeyRecordField
        :model-value="binding(action, settings.workbenchShortcuts)"
        :setting-key="action"
        :default-value="shortcutDefaults[action]"
      />
    </div>
  </section>
</template>

<style scoped>
.shortcut-manager {
  max-width: 720px;
  margin: 0 auto;
}
h2 {
  font-size: 1.4rem;
  font-weight: 600;
}
h3 {
  margin-top: 1.5rem;
  color: var(--peek-muted);
  font-size: 0.85rem;
  font-weight: 600;
}
.binding-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(160px, 40%);
  align-items: center;
  gap: 1rem;
  padding: 14px 0;
  border-bottom: 1px solid var(--peek-border);
}
strong {
  font-size: 0.9rem;
  font-weight: 500;
}
p {
  color: var(--peek-muted);
  font-size: 0.8rem;
  margin-top: 4px;
}
@media (max-width: 520px) {
  .binding-row {
    grid-template-columns: 1fr;
    gap: 0.5rem;
  }
}
</style>

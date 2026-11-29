import { computed, type Ref } from "vue";
import { useLocalProfile } from "@/services/settings/localProfile";
import type { AppLanguage } from "@/types/setting";

export function useConversationGreeting(
  greetingKey: Ref<string | number>,
  language: Ref<AppLanguage>,
  workspaceName: Ref<string | undefined>,
) {
  const profile = useLocalProfile();
  const variants = ["time", "plans", "start", "question"] as const;
  type Greeting = { key: string | number; variant: (typeof variants)[number]; hour: number };
  const greeting = computed<Greeting>((previous) => {
    const key = greetingKey.value;
    if (previous?.key === key) return previous;
    const choices = variants.filter((variant) => variant !== previous?.variant);
    return {
      key,
      variant: choices[Math.floor(Math.random() * choices.length)],
      hour: new Date().getHours(),
    };
  });
  return computed(() => {
    const { variant, hour } = greeting.value;
    const { displayName, handle } = profile.value;
    const name = displayName.trim() || (handle !== "local" ? handle.trim() : "");
    const workspace = workspaceName.value;
    const zh = language.value === "zh-CN";
    let line: string;
    switch (variant) {
      case "time":
        if (hour < 5 || hour >= 18) line = zh ? "晚上好" : "Good evening";
        else if (hour < 11) line = zh ? "早上好" : "Good morning";
        else if (hour < 14) line = zh ? "中午好" : hour < 12 ? "Good morning" : "Good afternoon";
        else line = zh ? "下午好" : "Good afternoon";
        return zh ? `${name ? name + "，" : ""}${line}！` : `${line}${name ? ", " + name : ""}!`;
      case "plans":
        line = zh ? "你想做些什么？" : "What would you like to do?";
        break;
      case "start":
        line = workspace
          ? zh
            ? `今天想在 ${workspace} 里做点什么？`
            : `What shall we work on in ${workspace}?`
          : zh
            ? "今天想从哪里开始？"
            : "Where shall we start today?";
        break;
      case "question":
        line = zh ? "有什么想聊的吗？" : "What's on your mind?";
        break;
    }
    if (!name) return line;
    return zh ? `${name}，${line}` : `${name}, ${line.charAt(0).toLowerCase()}${line.slice(1)}`;
  });
}

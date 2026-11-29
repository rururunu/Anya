import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { relaunch } from "@tauri-apps/plugin-process";

export type UpdaterCheckResult =
  | { status: "available"; version: string; notes: string; downloaded: boolean }
  | { status: "up-to-date" }
  | { status: "unavailable"; reason: string };

export type UpdaterProgress = {
  phase: "idle" | "checking" | "downloading" | "installing" | "relaunching";
  downloadedBytes: number;
  totalBytes: number;
};

type NativeProgressEvent =
  | { event: "Started"; data: { contentLength?: number | null } }
  | { event: "Progress"; data: { chunkLength: number } }
  | { event: "Finished" };

type NativeUpdateCheck = {
  status: "available" | "up-to-date";
  version: string;
  notes: string;
  downloaded: boolean;
};

function isUpdaterSupported() {
  return import.meta.env.PROD && "__TAURI_INTERNALS__" in window;
}

function normalizeError(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}

/** Check GitCode first, then GitHub. Pass `download` to prefetch the installer before returning. */
export async function checkForAppUpdate(options?: {
  download?: boolean;
}): Promise<UpdaterCheckResult> {
  if (!isUpdaterSupported()) {
    return { status: "unavailable", reason: "updater-not-supported" };
  }

  try {
    const result = await invoke<NativeUpdateCheck>("check_app_update", {
      download: Boolean(options?.download),
    });
    if (result.status === "up-to-date") return { status: "up-to-date" };
    return {
      status: "available",
      version: result.version,
      notes: result.notes ?? "",
      downloaded: result.downloaded,
    };
  } catch (error) {
    return { status: "unavailable", reason: normalizeError(error) };
  }
}

/** Install the prefetched package, downloading it first when prefetch has not finished. */
export async function installCachedUpdate(
  onProgress?: (progress: UpdaterProgress) => void,
): Promise<void> {
  let downloadedBytes = 0;
  let totalBytes = 0;
  let unlisten: UnlistenFn | undefined;

  try {
    unlisten = await listen<NativeProgressEvent>("updater://progress", (event) => {
      switch (event.payload.event) {
        case "Started":
          totalBytes = event.payload.data.contentLength ?? 0;
          downloadedBytes = 0;
          onProgress?.({ phase: "downloading", downloadedBytes: 0, totalBytes });
          break;
        case "Progress":
          downloadedBytes += event.payload.data.chunkLength;
          onProgress?.({ phase: "downloading", downloadedBytes, totalBytes });
          break;
        case "Finished":
          onProgress?.({ phase: "installing", downloadedBytes, totalBytes });
          break;
      }
    });

    await invoke("download_and_install_update");

    onProgress?.({ phase: "relaunching", downloadedBytes, totalBytes });
    await relaunch();
  } finally {
    unlisten?.();
  }
}

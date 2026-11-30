import { defineStore } from "pinia";

import { checkForAppUpdate, installCachedUpdate, type UpdaterProgress } from "@/services/updater";

type UpdaterStatus = "idle" | "checking" | "available" | "up-to-date" | "downloading" | "error";

/** How often to look for a release while the app stays open. */
const UPDATE_POLL_INTERVAL_MS = 5 * 60 * 1000;

export const useUpdaterStore = defineStore("updater", {
  state: () => ({
    status: "idle" as UpdaterStatus,
    latestVersion: "",
    releaseNotes: "",
    errorMessage: "",
    packageReady: false,
    prefetchedVersion: "",
    prefetching: false,
    manualEpoch: 0,
    progress: {
      phase: "idle",
      downloadedBytes: 0,
      totalBytes: 0,
    } as UpdaterProgress,
    lastCheckedAt: 0,
    pollTimerId: null as ReturnType<typeof setInterval> | null,
  }),

  getters: {
    updateAvailable: (state) => state.status === "available" || state.status === "downloading",
    isBusy: (state) =>
      state.status === "checking" ||
      state.status === "downloading" ||
      state.progress.phase === "installing",
  },

  actions: {
    async check(options: { silent?: boolean } = {}) {
      if (this.status === "checking" || this.status === "downloading") return;
      if (this.progress.phase === "installing" || this.progress.phase === "relaunching") return;

      const silent = Boolean(options.silent);
      if (silent && this.prefetching) return;

      const seenManual = this.manualEpoch;
      if (!silent) this.manualEpoch += 1;

      if (!silent) {
        this.status = "checking";
        this.errorMessage = "";
        this.progress = { phase: "checking", downloadedBytes: 0, totalBytes: 0 };
      } else {
        this.prefetching = true;
      }

      try {
        const result = await checkForAppUpdate({ download: silent });
        this.lastCheckedAt = Date.now();

        const statusNow = this.status as UpdaterStatus;
        if (
          statusNow === "downloading" ||
          this.progress.phase === "installing" ||
          this.progress.phase === "relaunching"
        ) {
          return;
        }

        if (silent && seenManual !== this.manualEpoch) {
          if (result.status === "available" && result.downloaded) {
            this.prefetchedVersion = result.version;
            if (this.latestVersion === result.version) this.packageReady = true;
          }
          return;
        }

        if (result.status === "available") {
          if (result.downloaded) this.prefetchedVersion = result.version;
          const ready = result.downloaded || this.prefetchedVersion === result.version;
          if (silent && !ready) return;

          this.status = "available";
          this.latestVersion = result.version;
          this.releaseNotes = result.notes;
          this.errorMessage = "";
          this.packageReady = ready;
          if (!silent) {
            this.progress = { phase: "idle", downloadedBytes: 0, totalBytes: 0 };
          }
          return;
        }

        if (result.status === "up-to-date") {
          this.status = "up-to-date";
          this.latestVersion = "";
          this.releaseNotes = "";
          this.errorMessage = "";
          this.packageReady = false;
          this.prefetchedVersion = "";
          if (!silent) {
            this.progress = { phase: "idle", downloadedBytes: 0, totalBytes: 0 };
          }
          return;
        }

        if (silent) {
          if (this.status === "checking") this.status = "idle";
          return;
        }

        this.packageReady = false;
        this.prefetchedVersion = "";
        this.status = "error";
        this.latestVersion = "";
        this.releaseNotes = "";
        this.errorMessage = result.reason;
        this.progress = { phase: "idle", downloadedBytes: 0, totalBytes: 0 };
      } finally {
        if (silent) this.prefetching = false;
      }
    },

    async install() {
      if (!this.updateAvailable || this.isBusy) return;

      this.status = "downloading";
      this.errorMessage = "";
      this.progress = this.packageReady
        ? { phase: "installing", downloadedBytes: 0, totalBytes: 0 }
        : { phase: "downloading", downloadedBytes: 0, totalBytes: 0 };

      try {
        await installCachedUpdate(this.latestVersion, (progress) => {
          this.progress = progress;
        });
      } catch (error) {
        this.status = "available";
        this.progress = { phase: "idle", downloadedBytes: 0, totalBytes: 0 };
        this.errorMessage = error instanceof Error ? error.message : String(error);
      }
    },

    /** Start periodic silent checks while the workbench stays open. */
    startPolling() {
      this.stopPolling();
      void this.check({ silent: true });
      this.pollTimerId = setInterval(() => {
        void this.check({ silent: true });
      }, UPDATE_POLL_INTERVAL_MS);
    },

    stopPolling() {
      if (this.pollTimerId != null) {
        clearInterval(this.pollTimerId);
        this.pollTimerId = null;
      }
    },

    resetTransientError() {
      if (this.status === "error") {
        this.status = "idle";
      }
      this.errorMessage = "";
    },
  },
});

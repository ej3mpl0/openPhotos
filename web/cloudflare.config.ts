import { defineConfig } from "cf/config";

export default defineConfig({
  worker: {
    name: "openphotos-dev-web",
    compatibilityDate: "2026-01-01",
    workersDev: false,
    previewUrls: false,
    assets: { htmlHandling: "auto-trailing-slash" },
  },
});

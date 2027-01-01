import assert from "node:assert/strict";
import { readFileSync, statSync } from "node:fs";
import test from "node:test";
import { runInNewContext } from "node:vm";

const root = new URL("../public/", import.meta.url);
const read = path => readFileSync(new URL(path, root), "utf8");
const html = read("index.html");
const repo = "https://github.com/ej3mpl0/openPhotos/releases";

test("the page and stylesheet reference files inside public/", () => {
  const sources = [
    ...html.matchAll(/\b(?:src|href)=["']([^"']+)["']/gi),
    ...read("styles.css").matchAll(/url\(\s*["']?([^)"']+)["']?\s*\)/gi),
  ];
  for (const [, path] of sources) {
    if (path.startsWith("#")) {
      assert.ok(html.includes(`id="${path.slice(1)}"`), `Broken anchor ${path}`);
    } else if (!/^(?:https?:|data:|mailto:)/i.test(path)) {
      const file = new URL(path.replace(/^\//, ""), root);
      assert.ok(file.href.startsWith(root.href), path);
      assert.ok(statSync(file).isFile(), path);
    }
  }
});

test("downloads do not pin a version or replace the Microsoft Store link", () => {
  assert.match(html, /src="releases\.js"/);
  assert.doesNotMatch(html, /\/releases\/(?:download|tag)\//);
  assert.match(html, /https:\/\/apps\.microsoft\.com\/store\/detail\/9P1VHW30T3HL\?cid=DevShareMCLPCS/);
  const links = html.match(/<a\b[^>]*data-release-file="[^"]+"[^>]*>/g) ?? [];
  for (const kind of ["installer", "zip", "checksums"]) {
    assert.ok(links.some(link => link.includes(`data-release-file="${kind}"`)), kind);
  }
  for (const link of links) assert.ok(link.includes(`href="${repo}/latest`), link);
});

// Feed the browser script a simulated release so builds don't depend on the API.
async function resolveDownloads(release) {
  const links = ["installer", "zip", "checksums"].map(releaseFile => ({
    dataset: { releaseFile }, addEventListener() {},
  }));
  const label = {};
  runInNewContext(read("releases.js"), {
    AbortController, setTimeout, clearTimeout,
    navigator: { onLine: true },
    window: { addEventListener() {}, fetch: true, AbortController },
    document: {
      addEventListener() {},
      querySelector: () => label,
      querySelectorAll: () => links,
      visibilityState: "visible",
    },
    fetch: async url => {
      assert.equal(url, "https://api.github.com/repos/ej3mpl0/openPhotos/releases/latest");
      return { ok: Boolean(release), json: async () => release };
    },
  });
  await new Promise(resolve => setImmediate(resolve));
  return links.map(link => link.href);
}

const base = repo + "/download/v9.8.7/";
const asset = name => ({ name, state: "uploaded", size: 123, browser_download_url: base + name });
const setup = "OpenPhotos-Setup-9.8.7-x64.exe";
const zip = "OpenPhotos-9.8.7-windows-x64.zip";
const sums = "SHA256SUMS.txt";

test("a new release selects the x64 installer, portable ZIP and checksums", async () => {
  const release = { tag_name: "v9.8.7", assets: [asset("OpenPhotos.exe"), asset(zip), asset(sums), asset(setup)] };
  assert.deepEqual(await resolveDownloads(release), [base + setup, base + zip, base + sums]);
});

test("an incomplete, unavailable or preview release never links to an old installer", async () => {
  const fallback = repo + "/latest";
  const wrongHost = { ...asset(setup), browser_download_url: "https://example.invalid/" + setup };
  const partial = { tag_name: "v9.8.7", assets: [asset("OpenPhotos.exe"), wrongHost, asset(sums)] };
  assert.deepEqual(await resolveDownloads(partial), [fallback, fallback, base + sums]);
  for (const release of [null, { ...partial, prerelease: true }, { ...partial, draft: true }]) {
    assert.deepEqual(await resolveDownloads(release), Array(3).fill(fallback));
  }
});

/* Resolve the latest stable Windows downloads without pinning a release at build time. */
(() => {
  'use strict';
  const repo = 'ej3mpl0/openPhotos';
  const releases = 'https://github.com/' + repo + '/releases';
  const latest = releases + '/latest';
  const api = 'https://api.github.com/repos/' + repo + '/releases/latest';
  const links = Array.from(document.querySelectorAll('a[data-release-file]'));
  const version = document.querySelector('[data-release-version]');
  const names = { installer:'Windows x64 installer', zip:'Windows x64 portable ZIP', checksums:'SHA-256 checksums' };
  let validUntil = 0;
  let pending = null;

  // Allow only the published files for this repository and tag. In particular,
  // OpenPhotos.exe is the standalone app, not the per-user Windows installer.
  function readRelease(data) {
    const tag = data?.tag_name;
    const match = typeof tag === 'string' && /^v?(\d+(?:\.\d+){1,3})$/i.exec(tag);
    if (!match || data.draft || data.prerelease || !Array.isArray(data.assets)) return null;
    const number = match[1];
    const expected = {
      installer:'OpenPhotos-Setup-' + number + '-x64.exe',
      zip:'OpenPhotos-' + number + '-windows-x64.zip',
      checksums:'SHA256SUMS.txt'
    };
    const urls = {};
    for (const [kind, name] of Object.entries(expected)) {
      const url = releases + '/download/' + tag + '/' + name;
      const asset = data.assets.find(a => a?.name === name && a.browser_download_url === url);
      if (asset && asset.state === 'uploaded' && asset.size > 0) urls[kind] = url;
    }
    return {number, urls};
  }

  function display(release) {
    for (const link of links) {
      const kind = link.dataset.releaseFile;
      const direct = release?.urls[kind];
      link.href = direct || latest;
      link.title = direct ? 'OpenPhotos ' + release.number + ' · ' + names[kind] : 'Latest stable release on GitHub';
    }
    if (version) version.textContent = release ? ' in ' + release.number : '';
  }

  async function load() {
    const controller = new AbortController();
    const timeout = setTimeout(() => controller.abort(), 4500);
    try {
      const res = await fetch(api, {
        credentials:'omit', referrerPolicy:'no-referrer', cache:'no-store',
        headers:{Accept:'application/vnd.github+json'}, signal:controller.signal
      });
      return res.ok ? readRelease(await res.json()) : null;
    } catch {
      return null;
    } finally {
      clearTimeout(timeout);
    }
  }

  function refresh() {
    if (pending) return pending;
    if (Date.now() < validUntil || document.visibilityState === 'hidden') return;
    if (!navigator.onLine || !window.fetch || !window.AbortController) {
      display(null);
      return;
    }
    // Never leave an expired URL available to a new tab or a context-menu click.
    for (const link of links) {
      link.href = link.dataset.releaseFile === 'checksums' ? latest + '/download/SHA256SUMS.txt' : latest;
    }
    pending = load().then(release => {
      display(release);
      validUntil = Date.now() + (release ? 60000 : 15000);
    }).finally(() => { pending = null; });
    return pending;
  }

  // A fast click shares the in-flight lookup. Recheck old tabs on interaction
  // instead of polling GitHub in the background.
  for (const link of links) {
    link.addEventListener('pointerenter', refresh);
    link.addEventListener('focus', refresh);
    link.addEventListener('pointerdown', refresh);
    link.addEventListener('contextmenu', refresh);
    link.addEventListener('click', event => {
      if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey ||
          event.shiftKey || event.altKey || link.target === '_blank') return;
      const ready = refresh();
      if (!ready) return;
      event.preventDefault();
      ready.then(() => window.location.assign(link.href));
    });
  }
  window.addEventListener('pageshow', refresh);
  window.addEventListener('online', () => { validUntil = 0; refresh(); });
  document.addEventListener('visibilitychange', refresh);
  refresh();
})();

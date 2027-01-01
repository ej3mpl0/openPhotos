# OpenPhotos website

[Guía de publicación en español](README.es.md)

[openphotos.dev](https://openphotos.dev/) is a static site hosted by the Cloudflare Worker `openphotos-dev-web`. Edit the files in [public/](public/). There is no separate generator or application server.

| To change | Edit |
| --- | --- |
| Copy, buttons, screenshots and page sections | [public/index.html](public/index.html) |
| Typography, layout, mobile styles and animation | [public/styles.css](public/styles.css) |
| Photo reel, interactive viewer, gallery, editor and comparison | [public/app.js](public/app.js) |
| Windows release and download selection | [public/releases.js](public/releases.js) |
| Images and fonts | [public/assets/](public/assets/) |

## Preview and check a change

Open `web/public/index.html` or serve it over HTTP from the repository root with `python -m http.server 8080 --directory web/public`. The latter serves the site at [localhost:8080](http://localhost:8080).

To check the links, browser scripts, release selection and Cloudflare upload locally, use Node.js 24 and run the following from the repository root.

```sh
cd web
npm ci
npm run check
```

The last command runs the tests and a dry run. It needs no Cloudflare credentials. The [site notes](public/README.md) describe the demo controls, benchmark data, asset credits and release file names.

## Publish from GitHub

For a quick text change, [open index.html on GitHub](https://github.com/ej3mpl0/openPhotos/blob/main/web/public/index.html), click **Edit**, then **Commit changes**. Commit to `main` or merge a pull request into it. If you use a local checkout, push your commit to `main` with `git push origin main`.

Cloudflare Workers Builds watches `web/*` on `main`. It runs `npm test` from `web/` and publishes `web/public/` if the checks pass. Other branches do not deploy to production.

Desktop releases and website deployments are independent. The page checks the latest stable Windows release on GitHub in the browser, so publishing a new installer does not require a web commit.

If the connection needs to be restored, select **Workers & Pages → openphotos-dev-web → Settings → Build** in Cloudflare. Configure the existing Worker with the following settings.

| Setting | Value |
| --- | --- |
| Repository | `ej3mpl0/openPhotos` |
| Production branch | `main` |
| Root directory | `web` |
| Build command | `npm test` |
| Deploy command | `npm run deploy` |
| Build watch paths, include | `web/*` |
| Non-production branch builds | Off |

Keep credentials in Cloudflare. Only `public/` is served. Keep private files and local configuration outside that directory.

Find the commit and build logs in the Worker's **Builds** tab. To revert a site change, revert that commit in Git and push the revert to `main`. Cloudflare's **Deployments** tab also lets you roll back to an earlier Worker version.

For a manual deployment from an authorized computer, run `npm ci`, `npx cf auth login`, `npm test` and `npm run deploy` from `web/`. Verify the Cloudflare account and Worker name first.

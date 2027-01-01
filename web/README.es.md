# Cómo publicar cambios en openphotos.dev

El código está en [ej3mpl0/openPhotos, carpeta web](https://github.com/ej3mpl0/openPhotos/tree/main/web). [Cloudflare Workers](https://dash.cloudflare.com/?to=/:account/workers-and-pages) aloja la web en el proyecto `openphotos-dev-web`.

## Cambiar una frase desde GitHub

1. Abre [web/public/index.html](https://github.com/ej3mpl0/openPhotos/blob/main/web/public/index.html) y pulsa el lápiz **Edit**.
2. Cambia el texto y revisa las líneas modificadas antes de guardar.
3. Pulsa **Commit changes** y elige `main`. Los cambios de otras ramas se publican cuando se integran en `main`.
4. Abre el commit y revisa la comprobación **Workers Builds** de `openphotos-dev-web`. Cuando termine en verde, comprueba el cambio en [openphotos.dev](https://openphotos.dev/).

## Editar desde tu ordenador

Clona el repositorio una vez con `git clone https://github.com/ej3mpl0/openPhotos.git`. Desde la raíz de tu copia, actualiza `main` antes de empezar.

```sh
git switch main
git pull --ff-only
```

| Si quieres cambiar | Edita |
| --- | --- |
| Textos y botones | [web/public/index.html](https://github.com/ej3mpl0/openPhotos/blob/main/web/public/index.html) |
| Colores, tipografías y diseño móvil | [web/public/styles.css](https://github.com/ej3mpl0/openPhotos/blob/main/web/public/styles.css) |
| Carrusel, galería, editor y comparativa | [web/public/app.js](https://github.com/ej3mpl0/openPhotos/blob/main/web/public/app.js) |
| Fotos y fuentes | [web/public/assets/](https://github.com/ej3mpl0/openPhotos/tree/main/web/public/assets) |
| Detección del instalador y el ZIP | [web/public/releases.js](https://github.com/ej3mpl0/openPhotos/blob/main/web/public/releases.js) |

Abre `web/public/index.html` en el navegador para ver la página. Con Node.js 24 puedes comprobar los enlaces y simular el despliegue. El comando `npm run check` no publica cambios.

```sh
cd web
npm ci
npm run check
cd ..
```

Si has cambiado el texto de la página, revisa el archivo preparado antes de subir el commit.

```sh
git add web/public/index.html
git diff --cached
git commit -m "Update the OpenPhotos homepage copy"
git push origin main
```

## Ajustes de Cloudflare

En [Workers & Pages](https://dash.cloudflare.com/?to=/:account/workers-and-pages), selecciona **openphotos-dev-web → Settings → Builds**. Conserva el Worker existente para mantener el dominio y su historial de versiones.

| Ajuste | Valor |
| --- | --- |
| Repositorio | `ej3mpl0/openPhotos` |
| Rama de producción | `main` |
| Root directory | `web` |
| Build command | `npm test` |
| Deploy command | `npm run deploy` |
| Build watch paths → Include | `web/*` |
| Publicación de otras ramas | Desactivada |

Si Cloudflare indica que el token se ha eliminado o renovado, entra en **Builds → API token → Edit → Create new token** y guarda. Después abre la compilación fallida en **Builds** y pulsa **Retry build**. Guarda las credenciales únicamente en Cloudflare.

Para recuperar rápidamente una versión anterior, usa **Deployments → Rollback**. Revierte también el commit problemático en GitHub para que la siguiente publicación mantenga la corrección.

## Publicar una nueva versión de la app

La web consulta la [última versión estable](https://github.com/ej3mpl0/openPhotos/releases/latest) en el navegador. Si mantienes los nombres `OpenPhotos-Setup-{version}-x64.exe`, `OpenPhotos-{version}-windows-x64.zip` y `SHA256SUMS.txt`, las descargas se actualizan sin editar la página. Los cambios en `web/` y las versiones de la aplicación se publican por separado.

[Documentación del proyecto](https://github.com/ej3mpl0/openPhotos/tree/main/web#publish-from-github) · [Guía de Workers Builds](https://developers.cloudflare.com/workers/ci-cd/builds/)

// Compose real screenshots with the OpenPhotos studio and night artwork.
// Only this optional publishing tool needs Node. No HTTP, telemetry or UI capture.
import { createCanvas, GlobalFonts, loadImage } from '@napi-rs/canvas'
import { mkdir, writeFile, copyFile } from 'node:fs/promises'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const here = path.dirname(fileURLToPath(import.meta.url))
const [screens, out, docs] = process.argv.slice(2).map(p => path.resolve(p))
if (!screens || !out) throw Error('node render.mjs <screens> <output> [readme-images]')
const sub = ['01-Studio', '02-Night', '03-No-headlines', '04-Screenshots']
await Promise.all([...sub.map(folder => path.join(out, folder)), ...(docs ? [docs] : [])]
  .map(folder => mkdir(folder, { recursive: true })))

for (const [family, face, variant] of [
  ['Studio', 'dm-sans', '600-normal'], ['Night', 'instrument-serif', '400-normal']
]) {
  const name = face + '-latin-' + variant + '.woff2'
  if (!GlobalFonts.registerFromPath(path.join(here, 'node_modules/@fontsource', face, 'files', name), family)) {
    throw Error('Font not available: ' + name)
  }
}

// Keep the names of the native renders stable for the guide. The Store
// gallery is numbered by display order, matching the localized captions.
const items = [
  ['01-viewer', 'Photos and videos\nin one window', 'Your photos and videos, together.'],
  ['11-draw', 'Draw on a photo, then copy or save it', 'Point out the details.'],
  ['05-video', 'Jump back or forward ten seconds', 'Replay the moment.'],
  ['10-trim', 'Pick the start and end of your clip', 'Keep your favorite part.'],
  ['03-compare', 'Compare two photos\nwith synchronized zoom', 'Two shots. One keeper.'],
  ['04-crop', 'Crop a copy and keep the original', 'Find the right frame.'],
  ['02-gallery', 'Find your favorites in any folder', 'Every folder is a gallery.'],
  ['09-speed', 'Choose a speed or go straight back to 1×', 'Watch at your own pace.'],
  ['06-home', 'Open a file, drop a folder\nor paste a screenshot', 'Your photos stay on your PC.']
]
const gallery = items.findIndex(([name]) => name === '02-gallery')
const home = items.findIndex(([name]) => name === '06-home')

const width = 2560, height = 1440, base = 1672, scale = width / base
const sheet = () => createCanvas(width, height)
const [studio, albums, night, cover] = await Promise.all(['studio', 'albums', 'night', 'cover']
  .map(name => loadImage(path.join(here, 'backgrounds', name + '.jpg'))))
const images = await Promise.all(items.map(([name]) => loadImage(path.join(screens, name + '.png'))))
if (images.some(s => s.width !== 1920 || s.height !== 1080)) throw Error('Use 1920 x 1080 app screenshots')
const save = async (c, file) => writeFile(file, await c.encode('png'))
const jpg = async (c, file, w) => {
  const small = createCanvas(w, Math.round(c.height / c.width * w))
  const g = small.getContext('2d')
  g.imageSmoothingQuality = 'high'
  g.drawImage(c, 0, 0, small.width, small.height)
  await writeFile(file, await small.encode('jpeg', 92))
}

function backdrop(c, image) {
  const g = c.getContext('2d')
  g.imageSmoothingEnabled = true
  g.imageSmoothingQuality = 'high'
  g.drawImage(image, 0, 0, width, height)
  g.scale(scale, scale)
  return g
}

function windowFrame(g, screen, x, y, w, radius = 9) {
  const h = w * 9 / 16
  g.save()
  g.beginPath()
  g.roundRect(x, y, w, h, radius)
  for (const [blur, offset, alpha] of [[37, 15, .29], [9, 3, .26]]) {
    g.fillStyle = '#121719'
    g.shadowColor = 'rgba(0,12,22,' + alpha + ')'
    g.shadowBlur = blur * scale
    g.shadowOffsetY = offset * scale
    g.fill()
  }
  g.shadowColor = 'transparent'
  g.clip()
  g.drawImage(screen, x, y, w, h)
  g.lineWidth = 1.4
  g.strokeStyle = '#ffffff3c'
  g.stroke()
  g.restore()
}

// Map the unmodified window to a softly rounded quadrilateral in the studio
// scene. Solve the inverse perspective transform once, then sample the UI
// without subdividing it into the visible triangles of a CSS-style mesh.
function perspective(image, points) {
  const [[xa, ya], [xb, yb], [xc, yc], [xd, yd]] = points
  const dx = xa - xb + xc - xd, dy = ya - yb + yc - yd
  const denom = (xb - xc) * (yd - yc) - (xd - xc) * (yb - yc)
  const p = (dx * (yd - yc) - (xd - xc) * dy) / denom
  const q = ((xb - xc) * dy - dx * (yb - yc)) / denom
  const a = xb - xa + p * xb, b = xd - xa + q * xd
  const d = yb - ya + p * yb, e = yd - ya + q * yd
  const iw = image.width, ih = image.height
  const input = createCanvas(iw, ih).getContext('2d')
  input.drawImage(image, 0, 0)
  const s = input.getImageData(0, 0, iw, ih).data
  const layer = sheet()
  const g = layer.getContext('2d')
  const raster = g.createImageData(width, height)
  const dst = raster.data
  for (let j = 0; j < height; j++) {
    const y = (j + .5) / scale
    for (let i = 0; i < width; i++) {
      const x = (i + .5) / scale
      const aa = a - p*x, bb = b - q*x, dd = d - p*y, ee = e - q*y
      const det = aa*ee - bb*dd
      const u = ((x - xa)*ee - (y - ya)*bb) / det
      const v = (aa*(y - ya) - dd*(x - xa)) / det
      if (u < -.002 || v < -.002 || u > 1.002 || v > 1.002) continue
      const tx = Math.max(0, Math.min(iw - 1.001, u*iw - .5))
      const ty = Math.max(0, Math.min(ih - 1.001, v*ih - .5))
      const ip = Math.floor(tx), jp = Math.floor(ty)
      const fx = tx - ip, fy = ty - jp
      const from = (jp*iw + ip)*4, to = (j*width + i)*4
      for (let k = 0; k < 3; k++) {
        const pos = from + k
        const row1 = s[pos] * (1-fx) + s[pos+4] * fx
        const row2 = s[pos+iw*4] * (1-fx) + s[pos+iw*4+4] * fx
        dst[to+k] = row1 * (1-fy) + row2 * fy
      }
      dst[to+3] = 255
    }
  }
  g.putImageData(raster, 0, 0)
  return layer
}

function outline(g, points, radius) {
  const towards = ([x,y], [u,v]) => {
    const t = radius / Math.hypot(u-x,v-y)
    return [x+t*(u-x), y+t*(v-y)]
  }
  g.beginPath()
  for (let i = 0; i < 4; i++) {
    const point = points[i]
    const before = towards(point, points[(i+3)%4])
    if (i === 0) g.moveTo(...before)
    else g.lineTo(...before)
    g.quadraticCurveTo(...point, ...towards(point, points[(i+1)%4]))
  }
  g.closePath()
}

function coverWindow(g, image, withTitle) {
  const points = withTitle
    ? [[228,239], [1218,171], [1427,675], [405,744]]
    : [[190,178], [1248,104], [1428,675], [346,746]]
  const surface = perspective(image, points)
  const [, , [right, high], [left, low]] = points
  g.save()
  // Light from the upper left, with a second tight contact shadow at the base.
  g.translate(left, low)
  g.rotate(Math.atan2(high-low,right-left))
  const span = Math.hypot(high-low,right-left)
  for (const [blur, opacity, length] of [[34, .48, 46], [9, .64, 15]]) {
    g.save()
    g.filter = 'blur(' + blur*scale + 'px)'
    g.fillStyle = 'rgba(26,24,44,' + opacity + ')'
    g.fillRect(-6, 8-length*.66, span+12, length)
    g.restore()
  }
  g.restore()
  const edge = g.createLinearGradient(255, 380, 1360, 620)
  for (const [x, c] of [[0,'#83d0db'],[.11,'#126286'],[.20,'#153e62'],[.72,'#3f8eab'],[.96,'#56bec0'],[1,'#224272']]) edge.addColorStop(x,c)
  g.save()
  g.translate(-3, 10)
  outline(g, points, 18)
  g.shadowColor = '#04132940'
  g.shadowBlur = 34 * scale
  g.shadowOffsetY = 12 * scale
  g.fillStyle = edge
  g.fill()
  g.restore()
  for (let i = 9; i > 0; --i) {
    g.save()
    g.translate(-i*.3, i)
    outline(g, points, 17)
    g.fillStyle = edge
    g.fill()
    g.restore()
  }
  g.save()
  outline(g, points, 16)
  g.clip()
  g.drawImage(surface, 0, 0, base, height/scale)
  g.strokeStyle = '#ffffff66'
  g.lineWidth = 2.2
  g.stroke()
  g.restore()
}

function studioScene(index, withTitle) {
  const c = sheet()
  const first = index === 0
  const g = backdrop(c, first ? studio : albums)
  const lines = items[index][1].split('\n')
  if (withTitle) {
    g.save()
    g.font = first ? '600 60px Studio' : '600 42px Studio'
    g.letterSpacing = first ? '-2.2px' : '-1.1px'
    const ink = g.createLinearGradient(first ? 46 : 265, 36, first ? 767 : 1420, 106)
    ink.addColorStop(0, '#1e4fa6')
    ink.addColorStop(.57, '#0b6aaa')
    ink.addColorStop(1, '#00827f')
    g.fillStyle = ink
    g.textAlign = first ? 'left' : 'center'
    const y = first ? 96 : (lines.length > 1 ? 83 : 108)
    lines.forEach((s, i) => g.fillText(s, first ? 54 : base/2, y+i*(first ? 70 : 51)))
    g.restore()
  }
  if (first) {
    coverWindow(g, images[index], withTitle)
  } else if (index === gallery || index === home) {
    const top = withTitle ? (index === gallery ? 163 : 180) : 73
    const w = withTitle ? 1190 : 1272
    const x = (base - w) / 2
    windowFrame(g, images[index === gallery ? 0 : gallery], x-56, top, w)
    windowFrame(g, images[index], x+56, top+53, w)
  } else {
    const w = withTitle ? 1232 : 1376
    const y = withTitle ? (lines.length > 1 ? 196 : 166) : 80
    windowFrame(g, images[index], (base - w)/2, y, w)
  }
  return c
}

function nightScene(index) {
  const c = sheet()
  const g = backdrop(c, night)
  g.font = '400 82px Night'
  g.letterSpacing = '-2.0px'
  g.fillStyle = '#fffaf4'
  g.textAlign = 'center'
  g.shadowColor = '#04132955'
  g.shadowBlur = 14
  g.fillText(items[index][2], base/2, 147)
  g.shadowColor = 'transparent'
  // Keep the editing and playback controls in frame.
  const tall = ['01-viewer', '02-gallery', '03-compare', '06-home'].includes(items[index][0])
  const w = tall ? 1504 : 1240
  windowFrame(g, images[index], (base - w)/2, tall ? 251 : 207, w, 23)
  return c
}

for (const [i, [name]] of items.entries()) {
  const file = String(i + 1).padStart(2, '0') + name.slice(2) + '.png'
  const first = studioScene(i, true)
  const second = nightScene(i)
  const plain = studioScene(i, false)
  for (const [n, c] of [first, second, plain].entries()) await save(c, path.join(out, sub[n], file))
  await copyFile(path.join(screens, name + '.png'), path.join(out, sub[3], file))
  if (docs) await jpg(plain, path.join(docs, name + '.jpg'), i ? 1088 : 1600)
  console.log(file)
}
const hero = createCanvas(1920, 1080)
hero.getContext('2d').drawImage(cover, 0, 0, 1920, 1080)
await save(hero, path.join(out, 'Cover-1920x1080.png'))
if (docs) {
  await jpg(hero, path.join(docs, 'cover.jpg'), 1280)
  for (const name of ['07-settings', '12-keep-edits']) {
    const shot = await loadImage(path.join(screens, name + '.png'))
    await jpg(shot, path.join(docs, name + '.jpg'), 1088)
  }
}

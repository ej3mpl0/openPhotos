/* OpenPhotos — no runtime dependencies. */
(() => {
  'use strict';
  const one = (selector, root = document) => root.querySelector(selector);
  const all = (selector, root = document) => Array.from(root.querySelectorAll(selector));

  // Mobile navigation retains normal fragment links.
  const navigation = one('.nav-group');
  const menuToggle = one('.menu-toggle');
  function setMenu(open) {
    navigation.classList.toggle('open', open);
    menuToggle.setAttribute('aria-expanded', String(open));
    menuToggle.setAttribute('aria-label', open ? 'Close menu' : 'Open menu');
  }
  menuToggle.addEventListener('click', event => {
    const open = !navigation.classList.contains('open');
    setMenu(open);
    if (open && event.detail === 0) one('#menu a').focus({preventScroll:true});
  });
  document.addEventListener('click', event => {
    if (!navigation.contains(event.target) || event.target.closest('a')) setMenu(false);
  });
  document.addEventListener('focusin', event => {
    if (!navigation.contains(event.target)) setMenu(false);
  });
  matchMedia('(max-width:760px)').addEventListener('change', () => setMenu(false));

  // One selection feeds the headline, the carousel and both views of the demo.
  const hero = one('.hero');
  const fan = one('.fan');
  const prints = all('.print');
  const photoAction = one('.photo-pill');
  const folderAction = one('.folder-pill');
  const lightbox = one('#viewer');
  const zoom = one('.zoom');
  const album = one('.album');
  const close = one('.close');
  const status = one('#reel-status');
  const favorites = new Set();
  const total = prints.length;
  const wrap = n => ((n % total) + total) % total;
  const distance = n => n - total * Math.round(n / total);
  const clamp = (n, min, max) => Math.min(max, Math.max(min, n));
  const reduced = matchMedia('(prefers-reduced-motion:reduce)');
  const narrow = matchMedia('(max-width:760px)');
  const ease = 'cubic-bezier(.21,.76,.24,1)';
  let index = prints.findIndex(button => button.hasAttribute('aria-current'));
  let returnTo = photoAction;
  let filter = 'all';
  let closing = false;
  const photoAt = pos => one('img', prints[wrap(pos)]);
  const nameAt = pos => prints[wrap(pos)].dataset.name;
  const inFolder = () => lightbox.open && lightbox.dataset.view === 'folder';

  function animate(element, frames, duration, delay = 0) {
    if (reduced.matches || !element.animate) return null;
    return element.animate(frames, { duration, delay, easing:ease, fill:'backwards' });
  }

  // The track moves through fractional photo positions. A neighbor clears the
  // front photo before changing layers, so the two never visibly snap across.
  const track = {x:index, target:index, velocity:0, last:0, frame:0};
  function curve(t, start, end, slopeA, slopeB) {
    const u = 1 - t;
    return (1 + 2*t)*u*u*start + t*u*u*slopeA + t*t*(3 - 2*t)*end - t*t*u*slopeB;
  }
  function offset(d) {
    const near = narrow.matches ? .72 : .676;
    if (d < .5) return curve(d*2, 0, .508, .535, .34);
    if (d < 1) return curve((d-.5)*2, .508, near, .34, .167);
    if (d < 2) return curve(d-1, near, 1.23, .334, .59);
    return 1.23 + (d-2)*.6;
  }
  function paint() {
    fan.classList.add('in-motion');
    for (let k=0; k<total; k++) {
      const item = prints[k];
      const delta = distance(k - track.x);
      const d = Math.abs(delta);
      const sign = Math.sign(delta);
      const s = item.style;
      if (d>=2.95 && s.visibility === 'hidden') continue;
      s.visibility = d >= 2.95 ? 'hidden' : 'visible';
      s.pointerEvents = d >= 2.65 ? 'none' : 'auto';
      if (d >= 2.95) continue;
      const x = sign * offset(d) * 100;
      const y = d < 1 ? 5.34*d*d : 5.34 + 10.68*(d-1) + 4.16*(d-1)**2;
      const scale = 1 - .1*d - .025*Math.max(0,d-1);
      const tilt = sign * (8*d - Math.max(0,d-1));
      s.transform = 'translate3d(' + (x-50) + '%, ' + y + '%, 0) scale(' + scale + ') rotate(' + tilt + 'deg)';
      s.zIndex = String(Math.round(1000 - 200*d));
      s.opacity = String(clamp((2.95 - d) / .56, 0, 1));
    }
  }
  function rest() {
    cancelAnimationFrame(track.frame);
    track.frame = 0;
    track.x = track.target = index;
    track.velocity = 0;
    fan.classList.remove('in-motion');
    for (const print of prints) print.removeAttribute('style');
  }
  // Exact critically damped motion keeps the same timing on 60 and 120 Hz
  // screens. Carry velocity through an interrupted move or a swipe release.
  function tick(now) {
    const dt = clamp((now - track.last) / 1000, 0, .08);
    track.last = now;
    const omega = 13.2;
    const gap = track.x - track.target;
    const falloff = Math.exp(-omega * dt);
    const v = track.velocity + gap * omega;
    track.x = track.target + (gap + v*dt) * falloff;
    track.velocity = (track.velocity - omega*v*dt) * falloff;
    if (reduced.matches || (Math.abs(track.x-track.target)<.00025 && Math.abs(track.velocity)<.004)) {
      rest();
      return;
    }
    paint();
    track.frame = requestAnimationFrame(tick);
  }
  function glide(to, instant = false) {
    if (instant || reduced.matches) { rest(); return; }
    track.target = to;
    if (track.frame) return;
    paint();
    track.last = performance.now();
    track.frame = requestAnimationFrame(tick);
  }
  reduced.addEventListener('change', () => { if (reduced.matches) rest(); });

  function updateThumbnail() {
    const stack = one('.stack');
    const next = photoAt(index).cloneNode(false);
    next.alt = '';
    next.removeAttribute('fetchpriority');
    const back = photoAt(index-1).cloneNode(false);
    back.alt = '';
    back.removeAttribute('fetchpriority');
    stack.replaceChildren(back,next);
    animate(next, [
      { opacity:.3, translate:'-.08em .04em', rotate:'-9deg' },
      { opacity:1, translate:'0 0', rotate:'0deg' }
    ], 385);
  }
  function announce() {
    status.textContent = 'Photo ' + (index+1) + ' of ' + total + ', ' + nameAt(index) +
      (favorites.has(index) ? ', favorite' : '');
  }
  function reflectFavorite() {
    const active = favorites.has(index);
    for (const control of all('[data-do="favorite"]')) {
      control.setAttribute('aria-pressed', String(active));
      control.title = (active ? 'Remove from favorites' : 'Add to favorites') + ' (A)';
    }
    syncFavorite();
  }
  function select(to, instant = false) {
    const previous = index;
    const followFocus = fan.contains(document.activeElement);
    index = wrap(to);
    prints.forEach((button, pos) => {
      const step = distance(pos - index);
      button.dataset.step = step;
      button.tabIndex = step === 0 ? 0 : -1;
      if (step === 0) button.setAttribute('aria-current','true');
      else button.removeAttribute('aria-current');
      if (Math.abs(step) > 2) button.setAttribute('aria-hidden','true');
      else button.removeAttribute('aria-hidden');
      button.setAttribute('aria-label', (step === 0 ? 'Open photo' : 'Show photo') + ' · ' + photoAt(pos).alt);
    });
    if (followFocus) prints[index].focus({preventScroll:true});
    glide(to, instant || lightbox.open);
    if (previous !== index) updateThumbnail();
    reflectFavorite();
    announce();
  }


  // Web port of the OpenPhotos window. The project keeps all sample media local.
  const op = lightbox;
  const $ = sel => one(sel,op);
  const $$ = sel => all(sel,op);
  const byCmd = cmd => $('[data-cmd="'+cmd+'"]');
  const workspace = $('.workspace');
  const mat = $('.picture-mat');
  const pane = $('.pinned');
  const info = $('.inspector');
  const pop = $('.op-pop');
  const prompt = $('.op-prompt');
  const search = $('#op-query');
  const tiles = $('.tiles');
  const scroll = $('.op-scroll');
  const strip = $('.op-strip');
  const dock = one('.op-dock');
  const originals = prints.map((button,id) => {
    const d = button.dataset;
    return {id, sample:true, name:d.fileName, w:+d.w, h:+d.h, bytes:+d.bytes, image:photoAt(id), alt:photoAt(id).alt};
  });
  const symbol = name => $('.op-'+name).cloneNode(true);
  const el = (tag, cls, text) => {
    const node = document.createElement(tag);
    if (cls) node.className = cls;
    if (text !== undefined) node.textContent = text;
    return node;
  };
  const makeButton = (cls,label) => {
    const button = el('button',cls);
    button.type = 'button';
    button.setAttribute('aria-label',label);
    return button;
  };
  const videoFile = file => Boolean(file?.video);
  const sample = file => Boolean(file?.sample);
  const activeStage = () => op.open && !inFolder();
  const compareNames = new Intl.Collator('en',{numeric:true,sensitivity:'base'}).compare;
  const keyed = (node,key,state) => node.setAttribute('aria-'+key,String(!!state));
  const setOn = (cmd,state) => keyed(byCmd(cmd),'pressed',state);
  const transition = (element,frames,duration,delay=0) => {
    const animation=animate(element,frames,duration,delay);
    return animation?.finished.catch(()=>{});
  };

  let files = originals, chosen = originals[index], directory = 'Pictures';
  let order = 'Name', reverse = false, tileSize = 228, columns = 5, showStrip = false;
  let current = null, comparison = null, infoOpen = false, slideTimer = 0, toasting = 0;
  let turns = 0, scale = null, pan = {x:0,y:0}, crop = null, fitted = 1;
  let popupSource = null;
  const removed = [];
  const library = () => files.filter(file=>!removed.includes(file));
  function listing() {
    const query = search.value.toLowerCase().trim();
    const entries = library().filter(file=>{
      if (filter==='photos' && videoFile(file)) return false;
      if (filter==='videos' && !videoFile(file)) return false;
      if (filter==='favorites' && !favorites.has(file.id)) return false;
      return !query || file.name.toLowerCase().includes(query);
    });
    const kind = file => file.name.split('.').pop().toLowerCase();
    entries.sort((a,b)=>{
      let sorted = 0;
      if (order==='Size') sorted = b.bytes-a.bytes;
      if (order==='Type') sorted = compareNames(kind(a),kind(b));
      return sorted || compareNames(a.name,b.name);
    });
    return reverse ? entries.reverse() : entries;
  }
  function message(text) {
    const note = $('.op-toast');
    clearTimeout(toasting);
    note.hidden = false;
    note.textContent = text;
    toasting = setTimeout(()=>note.hidden=true,2400);
  }
  function syncFavorite() {
    const active = chosen && favorites.has(chosen.id);
    setOn('favorite',active);
    byCmd('favorite').title = active ? 'Remove from favorites (A)' : 'Add to favorites (A)';
    for (const tile of $$('.tile,.frame')) {
      const file = tile.file;
      tile.classList.toggle('loved',favorites.has(file.id));
      tile.setAttribute('aria-label','Open '+file.name+(favorites.has(file.id)?', favorite':''));
    }
  }
  function toggleFavorite(file) {
    if (!file) return;
    if (favorites.has(file.id)) favorites.delete(file.id);
    else favorites.add(file.id);
    reflectFavorite();
    announce();
    $('.op-status').textContent = favorites.has(file.id) ? 'Added to favorites' : 'Removed from favorites';
    if (inFolder() && filter==='favorites') drawGallery();
    if (activeStage() && filter==='favorites' && !favorites.has(file.id)) {
      if (listing().length) viewFile(listing()[0]); else showFolder();
    }
  }
  function choose(file) {
    chosen = file;
    if (sample(file)) select(file.id,true);
    else syncFavorite();
  }
  function tileOf(file,small=false) {
    const node = makeButton(small?'frame':'tile','Open '+file.name);
    node.file = file;
    node.dataset.pos = file.id;
    node.title = file.name;
    const shot = el('span','tile-shot');
    const thumb = sample(file) ? file.image.cloneNode(false) : el(file.video?'video':'img');
    if (!sample(file)) {
      if (file.video) { thumb.muted = true; thumb.playsInline=true; thumb.preload='metadata'; }
      else {
        thumb.loading='lazy';
        thumb.addEventListener('load',()=>{
          file.w=thumb.naturalWidth;file.h=thumb.naturalHeight;
        },{once:true});
      }
      thumb.src = file.url;
    }
    thumb.alt = '';
    thumb.draggable=false;
    thumb.removeAttribute('fetchpriority');
    shot.append(thumb);
    const mark = el('span','mark');
    mark.append(symbol('HeartFull'));
    shot.append(mark);
    if (file.video) {
      const videoBadge = el('span','movie-badge');
      videoBadge.append(symbol('Movie')); shot.append(videoBadge);
    }
    node.append(shot);
    if (!small) node.append(el('span','tile-caption',file.name));
    node.classList.toggle('loved',favorites.has(file.id));
    if (file===chosen) node.setAttribute('aria-current','true');
    node.addEventListener('click',()=>viewFile(file,small?null:shot.getBoundingClientRect()));
    return node;
  }
  function layoutGallery() {
    const width = op.clientWidth;
    const pad = parseFloat(getComputedStyle(album).getPropertyValue('--pad')) || 26;
    const available = width - 2*pad;
    columns = Math.max(1,Math.round((available+12)/(tileSize+12)));
    if (width<540) columns = tileSize>=310?1:(tileSize<=150 && width>=300?3:2);
    const cell = (available+12)/columns;
    const height = Math.round(cell*.69)-4;
    tiles.style.setProperty('--cols',columns);
    tiles.style.setProperty('--thumb-h',height+'px');
    byCmd('smaller').disabled = tileSize<=138 || (width<540?columns===3:columns>=Math.round((available+12)/150));
    byCmd('larger').disabled = tileSize>=330 || (width<540?columns===1:columns<=Math.round((available+12)/342));
  }
  function locate(node) {
    if (!node) return;
    const r=scroll.getBoundingClientRect(), t=node.getBoundingClientRect();
    if (t.top<r.top+4) scroll.scrollTop+=t.top-r.top-4;
    else if (t.bottom>r.bottom-2) scroll.scrollTop+=t.bottom-r.bottom+2;
  }
  function drawGallery(reveal=false,enter=false) {
    const rows = listing();
    layoutGallery();
    $('.file-count').textContent = rows.length + (rows.length === 1 ? ' file':' files');
    $('#album-title').textContent = directory;
    $$('[data-filter]').forEach(item=>keyed(item,'pressed',item.dataset.filter===filter));
    setOn('all-favorites',filter==='favorites');
    byCmd('clear-search').hidden=!search.value;
    one('span',byCmd('sort')).textContent = order;
    byCmd('sort').setAttribute('aria-label','Sort by '+order);
    byCmd('sort').classList.toggle('descending',reverse);
    const empty = $('.empty');
    empty.hidden = rows.length>0;
    tiles.hidden = !rows.length;
    const blank = filter==='favorites' && !search.value;
    const videos = filter==='videos' && !search.value;
    const none = !library().length;
    byCmd('open-video').hidden=!videos || none;
    byCmd('clear').textContent=none?'Undo removal':'Clear filters';
    one('h3',empty).textContent = blank?'No favorites yet':'No matches';
    one('p',empty).textContent = blank?'Open a photo and press A to add it to favorites.':'Try another name or clear the filters.';
    if (videos) {
      one('h3',empty).textContent='No videos in this folder';
      one('p',empty).textContent='Choose a video to play on this device.';
    }
    if (none) {
      one('h3',empty).textContent='This folder is empty';
      one('p',empty).textContent='Restore a file to continue browsing.';
    }
    tiles.replaceChildren(...rows.map(file=>tileOf(file)));
    const buttons = Array.from(tiles.children);
    const selected = buttons.find(btn=>btn.file===chosen) || buttons[0];
    for (const [k,node] of buttons.entries()) {
      node.tabIndex = node===selected?0:-1;
      if (enter && k<32) animate(node,[{opacity:.08,translate:'0 6px'},{opacity:1,translate:'0 0'}],245,Math.min(135,Math.floor(k/columns)*31+(k%columns)*9));
    }
    if (reveal) locate(selected);
  }
  function clearFilter() {
    search.value='';filter='all';scroll.scrollTop=0;
  }
  function showFolder() {
    stopSlides(); clearCrop(); closeMenu(); fullScreen(false); comparison=null;
    const before = inFolder();
    op.dataset.view='folder';
    op.classList.remove('has-video');
    op.setAttribute('aria-label','OpenPhotos Gallery');
    $('.op-title').textContent = 'Gallery';
    $('.op-title').title = 'Gallery';
    if (current?.pause) current.pause();
    mat.replaceChildren(); setCompare(); current=null;
    strip.hidden=true; $('.op-frames').replaceChildren();
    album.hidden=false;
    if (!before) scroll.scrollTop=0;
    drawGallery(true,true);
    if (!before) close.focus({preventScroll:true});
  }
  function showStripRow() {
    const visible = showStrip && op.clientHeight>=250 && !op.classList.contains('immersive') && !editor && !inFolder();
    const entries = listing();
    strip.hidden = !visible || entries.length<2;
    setOn('strip',showStrip);
    if (strip.hidden) return;
    const cap = Math.max(1,Math.floor((op.clientWidth-130)/75));
    const selected = entries.indexOf(chosen);
    const start = clamp(selected-Math.floor(cap/2),0,Math.max(0,entries.length-cap));
    $('.op-frames').replaceChildren(...entries.slice(start,start+cap).map(file=>tileOf(file,true)));
  }
  function switchPhoto(dir) {
    if (editor || !activeStage()) return;
    let entries = listing();
    if (comparison) entries=entries.filter(file=>!file.video);
    if (entries.length<2) return;
    const next = entries[(entries.indexOf(chosen)+dir+entries.length)%entries.length];
    viewFile(next,null,dir);
  }

  // Geometry is measured in CSS pixels. A value of 1 corresponds to 100%.
  const cropZone = $('.crop-zone'), cropBox = $('.crop-box');
  const pictureSize = (file,rotation) => (rotation%2)
    ? {w:file.h||1,h:file.w||1} : {w:file.w||1,h:file.h||1};
  const fitScale = (element,box) => Math.min(1,element.clientWidth/box.w,element.clientHeight/box.h);
  const px = v => v+'px';
  const rounded = value => Math.round(value*100);
  const fileSize = file => {
    const n=file.bytes;
    if (n<1024) return n+' B';
    return n<1048576 ? (n/1024).toFixed(1)+' KB' : (n/1048576).toFixed(2)+' MB';
  };
  function renderDetails() {
    if (!infoOpen) return;
    const type = chosen.name.includes('.') ? chosen.name.split('.').pop().toUpperCase() : (chosen.video?'Video':'Image');
    const details = [
      ['File name', chosen.name], ['Folder', directory], ['Type',type],
      ['Dimensions', chosen.w ? chosen.w+' × '+chosen.h+' pixels':'—'],['Size',fileSize(chosen)],
      ['Source', sample(chosen)?'Sample pictures':'This device']
    ];
    one('dl',info).replaceChildren(...details.flatMap(([label,value])=>[el('dt','',label),el('dd','',value)]));
  }
  function newMedia(file) {
    const media = sample(file) ? file.image.cloneNode(false) : el(file.video?'video':'img');
    media.className = 'media';
    media.draggable = false;
    media.removeAttribute('fetchpriority');
    media.removeAttribute('loading');
    if (file.video) {
      media.controls=true; media.playsInline=true; media.preload='metadata';
      media.setAttribute('aria-label',file.name);
    } else media.alt = file.alt || file.name;
    const ready = () => {
      file.w = media.naturalWidth || media.videoWidth || file.w;
      file.h = media.naturalHeight || media.videoHeight || file.h;
      if (media===pane.firstElementChild) {layoutImage();return;}
      if (!op.open || media!==current) return;
      layoutImage();renderDetails();
    };
    media.addEventListener(file.video?'loadedmetadata':'load',ready,{once:true});
    media.addEventListener('error',()=>{
      if (media!==current || !op.open) return;
      stopSlides();
      const error=el('div','media-error','This browser can’t display this file.');
      const back=makeButton('op-secondary','Back to gallery');
      back.dataset.cmd='gallery'; back.textContent='Back to gallery'; error.append(back);
      mat.replaceChildren(error);
      current=null;
      op.classList.add('has-video');
    },{once:true});
    if (!sample(file)) media.src = file.url;
    return media;
  }
  function placeMedia(element,file,rotation,factor,point={x:0,y:0}) {
    const style=element.style;
    style.width=px((file.w||1)*factor);
    style.height=px((file.h||1)*factor);
    style.transform='translate(-50%, -50%) translate('+px(point.x)+', '+px(point.y)+') rotate('+(90*rotation)+'deg)';
  }
  function layoutImage(smooth=false) {
    if (!activeStage() || !current || !chosen) return;
    const area = pictureSize(chosen,turns);
    const old = smooth===true ? current.getBoundingClientRect() : null;
    const width=zoom.clientWidth,height=zoom.clientHeight;
    if (width<1 || height<1) return;
    fitted=fitScale(zoom,area);
    if (scale!==null) scale = clamp(scale,Math.min(.03,fitted),12);
    const factor = scale??fitted;
    const boundX=Math.max(0,(area.w*factor-width)/2);
    const boundY=Math.max(0,(area.h*factor-height)/2);
    pan.x=clamp(pan.x,-boundX,boundX);
    pan.y=clamp(pan.y,-boundY,boundY);
    zoom.classList.toggle('movable',!crop && (boundX>.01 || boundY>.01));
    placeMedia(current,chosen,turns,factor,pan);
    if (editor) placeMedia(drawing,chosen,turns,factor,pan);
    if (comparison && pane.firstElementChild) {
      const pin=pictureSize(comparison,0);
      const n=fitScale(pane,pin)*factor/fitted;
      const bx=Math.max(0,(pin.w*n-pane.clientWidth)/2), by=Math.max(0,(pin.h*n-pane.clientHeight)/2);
      placeMedia(pane.firstElementChild,comparison,0,n,{x:boundX?pan.x*bx/boundX:0,y:boundY?pan.y*by/boundY:0});
    }
    byCmd('actual').textContent = Math.max(.1,rounded(factor))+'%';
    byCmd('actual').setAttribute('aria-label',byCmd('actual').textContent+' — Show actual size');
    $('.op-dims').textContent = chosen.w ? area.w+' × '+area.h : '';
    if (crop) {
      cropZone.style.width=px(area.w*factor);
      cropZone.style.height=px(area.h*factor);
      cropZone.style.left=px((width-area.w*factor)/2);
      cropZone.style.top=px((height-area.h*factor)/2);
      drawCrop();
    }
    if (old && old.width && !editor) {
      const now=current.getBoundingClientRect();
      if (now.width>0) {
        const ratio=old.width/now.width;
        const x=old.left+old.width/2-now.left-now.width/2;
        const y=old.top+old.height/2-now.top-now.height/2;
        animate(mat,[{transform:'translate('+x+'px,'+y+'px) scale('+ratio+')'},{transform:'none'}],170);
      }
    }
  }
  function fitToWindow(smooth=false) {
    scale=null; pan={x:0,y:0}; layoutImage(smooth);
  }
  function zoomTo(to,event) {
    if (!activeStage() || crop || !current || chosen.video) return;
    const region=zoom.getBoundingClientRect();
    const x=event ? event.clientX-region.left-region.width/2 : 0;
    const y=event ? event.clientY-region.top-region.height/2 : 0;
    const old=scale??fitted;
    scale=clamp(to,Math.min(.03,fitted),12);
    pan.x=x-(x-pan.x)*scale/old;
    pan.y=y-(y-pan.y)*scale/old;
    layoutImage(!event);
  }
  function rotatePhoto(dir=1) {
    if (crop || !current || chosen.video) return;
    const media=current, oldWidth=media.getBoundingClientRect().width;
    turns=(turns+dir+4)%4;
    fitToWindow();
    const ratio=oldWidth/(media.getBoundingClientRect().height||1);
    animate(media,[{rotate:(-90*dir)+'deg',scale:String(ratio)},{rotate:'0deg',scale:'1'}],250);
  }
  function toggleInfo() {
    if (op.classList.contains('immersive')) fullScreen(false);
    infoOpen=!infoOpen; info.hidden=!infoOpen; setOn('info',infoOpen);
    renderDetails();layoutImage();
    if (infoOpen) animate(info,[{translate:'18px 0',opacity:0},{translate:'0 0',opacity:1}],220);
    else if (info.contains(document.activeElement)) byCmd('info').focus();
  }
  function setCompare(file=null) {
    comparison=file; pane.hidden=!file;
    setOn('compare',!!file);
    if (!file) pane.replaceChildren();
    else {
      pane.dataset.caption=file.name;
      pane.replaceChildren(newMedia(file));
    }
  }
  function comparePhotos() {
    if (chosen.video || crop || !current) return;
    if (comparison) { setCompare(); fitToWindow(); return; }
    if (listing().filter(item=>!item.video).length<2) { message('Choose a folder with at least two photos.');return; }
    stopSlides();setCompare(chosen);switchPhoto(1);
  }
  function viewFile(file,from=null,dir=0) {
    if (!file || closing) return;
    const wasFolder=inFolder();
    closeMenu();clearCrop();
    if (file.video) setCompare();
    choose(file);
    const entries=listing();
    turns=0; scale=null; pan={x:0,y:0};
    album.hidden=true;
    op.dataset.view='photo';
    op.classList.toggle('has-video',videoFile(file));
    op.setAttribute('aria-label','OpenPhotos viewer');
    $('.op-title').textContent=file.name;
    $('.op-title').title=file.name;
    $('.index').textContent=(entries.indexOf(file)+1)+'  /  '+entries.length;
    zoom.dataset.caption=file.name;
    for (const arrow of $$('.edge')) arrow.hidden=entries.length<=1;
    byCmd('strip').disabled=entries.length<2;
    byCmd('slide').disabled=entries.length<2;
    byCmd('compare').disabled=entries.filter(item=>!item.video).length<2;
    info.hidden=!infoOpen;setOn('info',infoOpen);
    if (current?.pause) current.pause();
    current=newMedia(file);
    mat.replaceChildren(current);
    pane.hidden=!comparison; setOn('compare',!!comparison);
    renderDetails(); showStripRow(); layoutImage();
    if (wasFolder) close.focus({preventScroll:true});
    if (from && chosen.w && from.width) {
      const dest=current.getBoundingClientRect();
      const dx=from.x+from.width/2-dest.x-dest.width/2;
      const dy=from.y+from.height/2-dest.y-dest.height/2;
      animate(current,[
        {opacity:.55,translate:px(dx)+' '+px(dy),scale:String(from.width/Math.max(1,dest.width))},
        {opacity:1,translate:'0 0',scale:'1'}
      ],320);
    } else if (dir || wasFolder) {
      animate(current,[{opacity:.42,translate:px(dir*26)+' 0'},{opacity:1,translate:'0 0'}],220);
    } else animate(current,[{opacity:.62},{opacity:1}],180);
  }

  // A local, non-destructive crop is exported only through Save a copy.
  let ratio=0, cropDrag=null;
  function clearCrop() {
    if (editor) finishEditing();
  }
  function drawCrop() {
    if (!crop) return;
    for (const [k,v] of Object.entries({left:crop.x,top:crop.y,width:crop.w,height:crop.h})) cropBox.style[k]=(v*100)+'%';
    const bounds=pictureSize(chosen,turns);
    $('.op-hint').textContent=Math.round(bounds.w*crop.w)+' × '+Math.round(bounds.h*crop.h);
    $('.op-hint').hidden=crop.w*cropZone.clientWidth<122 || crop.h*cropZone.clientHeight<45;
  }
  const normalizedRatio=()=>{
    if (!ratio) return 0;
    const bounds=pictureSize(chosen,turns);
    return (editor.vertical?1/ratio:ratio)*bounds.h/bounds.w;
  };
  function chooseRatio(value,swap=false) {
    if (!crop || !editor) return;
    const before=snapshotEdit();
    if (swap) editor.vertical=!editor.vertical;
    ratio=value;
    const proportion=normalizedRatio()||1;
    const w=Math.min(1,proportion),h=Math.min(1,1/proportion);
    crop={x:(1-w)/2,y:(1-h)/2,w,h};
    drawCrop();commitEdit(before);editorButtons();
  }
  function beginCrop() {
    if (!editor) {startEditing(true);return;}
    if (crop || !current || chosen.video) return;
    op.classList.add('cropping');cropZone.hidden=false;$('.op-crop-bar').hidden=false;
    crop={...editor.rect};editorButtons();fitToWindow();drawCrop();
  }
  const cropPoint=event=>{
    const r=cropZone.getBoundingClientRect();
    return {x:clamp((event.clientX-r.left)/r.width,0,1),y:clamp((event.clientY-r.top)/r.height,0,1)};
  };
  cropZone.addEventListener('pointerdown',event=>{
    if (!event.isPrimary || event.button!==0 || !crop) return;
    if (event.pointerType!=='touch') event.preventDefault();
    cropZone.setPointerCapture(event.pointerId);
    const corner=event.target.dataset.corner;
    const isWhole=crop.w>.99999 && crop.h>.99999;
    cropDrag={id:event.pointerId,start:cropPoint(event),corner,initial:{...crop},before:snapshotEdit(),
      draw:!corner && (isWhole || event.target===cropZone || event.shiftKey)};
  });
  function dragCrop(event) {
    if (!crop || !cropDrag || cropDrag.id!==event.pointerId) return;
    const {corner,initial,start}=cropDrag, pos=cropPoint(event);
    const dx=pos.x-start.x,dy=pos.y-start.y;
    if (Math.abs(dx)+Math.abs(dy)<.003) return;
    const p=normalizedRatio();
    const minX=Math.min(.04,12/Math.max(1,cropZone.clientWidth));
    const minY=Math.min(.04,12/Math.max(1,cropZone.clientHeight));
    if (cropDrag.draw) {
      const ex=dx<0?-1:1,ey=dy<0?-1:1;
      const limitX=ex<0?start.x:1-start.x,limitY=ey<0?start.y:1-start.y;
      let w=Math.min(limitX,Math.max(minX,Math.abs(dx))),h=Math.min(limitY,Math.max(minY,Math.abs(dy)));
      if (p) {w=Math.min(Math.max(w,h*p),limitX,limitY*p);h=w/p;}
      if (w>0 && h>0) crop={x:ex<0?start.x-w:start.x,y:ey<0?start.y-h:start.y,w,h};
    } else if (!corner) {
      crop.x=clamp(initial.x+dx,0,1-initial.w);crop.y=clamp(initial.y+dy,0,1-initial.h);
    } else {
      const left=corner.includes('w'),top=corner.includes('n');
      const alongX=left || corner.includes('e'),alongY=top || corner.includes('s');
      const centerX=initial.x+initial.w/2,centerY=initial.y+initial.h/2;
      const anchorX=initial.x+(left?initial.w:0),anchorY=initial.y+(top?initial.h:0);
      const limitX=!alongX?Math.min(centerX,1-centerX)*2:left?anchorX:1-anchorX;
      const limitY=!alongY?Math.min(centerY,1-centerY)*2:top?anchorY:1-anchorY;
      let w=alongX?clamp(initial.w+(left?-dx:dx),Math.min(minX,limitX),limitX):initial.w;
      let h=alongY?clamp(initial.h+(top?-dy:dy),Math.min(minY,limitY),limitY):initial.h;
      if (p) {
        w=Math.min(limitX,limitY*p,!alongY || (alongX && Math.abs(dx)>Math.abs(dy)*p)?w:h*p);h=w/p;
      }
      crop={x:!alongX?centerX-w/2:left?anchorX-w:anchorX,y:!alongY?centerY-h/2:top?anchorY-h:anchorY,w,h};
    }
    drawCrop();
  }
  cropZone.addEventListener('pointermove',dragCrop);
  cropZone.addEventListener('touchmove',event=>{
    if (event.cancelable && cropDrag) event.preventDefault();
  },{passive:false});
  cropZone.addEventListener('pointerup',dragCrop);
  cropZone.addEventListener('lostpointercapture',()=>{
    if (editor && cropDrag) commitEdit(cropDrag.before);
    cropDrag=null;
  });
  function exportCopy(copy=false) {
    if (!current || chosen.video || !current.naturalWidth) return;
    const file=chosen, area=pictureSize(file,turns);
    const rect=crop || editor?.rect || whole();
    const canvas=el('canvas');
    const width=Math.max(1,Math.round(area.w*rect.w)),height=Math.max(1,Math.round(area.h*rect.h));
    if (width*height>64000000 || Math.max(width,height)>16384) {message('Try a smaller crop for this browser.'); return;}
    canvas.width=width;canvas.height=height;
    const ctx=canvas.getContext('2d');
    if (!ctx) {message('This browser can’t save a copy.');return;}
    ctx.translate(area.w/2-Math.round(rect.x*area.w),area.h/2-Math.round(rect.y*area.h));
    ctx.rotate(turns*Math.PI/2);ctx.translate(-file.w/2,-file.h/2);
    ctx.drawImage(current,0,0);
    if (editor) editor.marks.forEach(mark=>paintInk(ctx,mark));
    const suffix=rect.w<.99999||rect.h<.99999?'-cropped':'-copy';
    const name=file.name.replace(/\.[^.]+$/,'')+suffix+'.png';
    const saved=editor;
    const blob=new Promise(resolve=>canvas.toBlob(resolve,'image/png'));
    if (copy) {
      const fallback=()=>message('Clipboard unavailable. Use Save a copy instead.');
      if (!navigator.clipboard?.write || !window.ClipboardItem) {fallback();return;}
      try {navigator.clipboard.write([new ClipboardItem({'image/png':blob})]).then(()=>message('Image copied.')).catch(fallback);}
      catch {fallback();}
      return;
    }
    blob.then(result=>{
      if (!result) {message('Couldn’t save this image.');return;}
      const link=el('a'); link.href=URL.createObjectURL(result);link.download=name;
      document.body.append(link);link.click();link.remove();
      setTimeout(()=>URL.revokeObjectURL(link.href),30000);
      if (chosen===file && saved && saved===editor) finishEditing(false);
    });
  }

  // OpenPhotos 1.1.0 photo editor. Marks use source-image coordinates.
  const drawing=$('.drawing'),thickness=$('#ink-thickness');
  const swatches={
    Red:'#ff5d5d',Orange:'#ff9b48',Yellow:'#ffdc50',Green:'#4bddab',
    Blue:'#479cff',Purple:'#b187ff',White:'#ffffff',Black:'#121417'
  };
  let editor=null,stroke=null,discardAction=null,inkFrame=0;
  Object.entries(swatches).forEach(([name,color])=>{
    const button=makeButton('swatch',name);
    button.style.setProperty('--swatch',color);button.title=name;
    button.addEventListener('click',()=>{
      if (!editor) return;
      editor.color=color;chooseTool(['eraser','pan'].includes(editor.tool)?'pen':editor.tool);
    });
    $('.palette').append(button);
  });
  const inkSize=()=>+thickness.value*(editor?.tool==='marker'?3:1);
  function reflectWidth() {
    const n=(+thickness.value-1)/(+thickness.max-1);
    thickness.style.setProperty('--progress',n*100+'%');
    $('.stroke-width output').value=inkSize()+' px';
  }
  thickness.addEventListener('input',reflectWidth);
  function chooseTool(kind) {
    if (!editor) return;
    if (crop) drawingMode();
    editor.tool=kind;
    $$('[data-tool]').forEach(button=>keyed(button,'pressed',button.dataset.tool===kind));
    $$('.swatch').forEach(button=>keyed(button,'pressed',swatches[button.title]===editor.color));
    drawing.classList.toggle('pass',kind==='pan');
    drawing.style.cursor=kind==='eraser'?'cell':'crosshair';
    reflectWidth();
  }
  const whole=()=>({x:0,y:0,w:1,h:1});
  const snapshotEdit=()=>({turns,ratio,marks:editor.marks,rect:{...(crop||editor.rect)},vertical:editor.vertical});
  function sameEdit(a,b) {
    return a.turns===b.turns && a.marks===b.marks && a.ratio===b.ratio && a.vertical===b.vertical &&
      ['w','h','x','y'].every(k=>Math.abs(a.rect[k]-b.rect[k])<1e-8);
  }
  function dirtyEdit() {
    if (!editor) return false;
    const rect=crop || editor.rect;
    return editor.marks.length>0 || turns!==editor.initial.turns || rect.w<.99999 || rect.h<.99999;
  }
  function editorButtons() {
    if (!editor) return;
    byCmd('undo-edit').disabled=!editor.undo.length;
    byCmd('redo-edit').disabled=!editor.redo.length;
    byCmd('clear-ink').disabled=!editor.marks.length;
    setOn('draw',!crop);setOn('crop-mode',!!crop);
    byCmd('swap').hidden=ratio<=1;
    $$('[data-ratio]').forEach(button=>{
      keyed(button,'pressed',+button.dataset.ratio===ratio);
      if (+button.dataset.ratio>1) {
        const preset=button.dataset.label||button.textContent;
        button.dataset.label=preset;
        button.textContent=editor.vertical?preset.split(':').reverse().join(':'):preset;
      }
    });
  }
  function commitEdit(before) {
    if (!editor || !before || sameEdit(before,snapshotEdit())) return;
    if (editor.undo.length>=80) editor.undo.shift();
    editor.undo.push(before);editor.redo.length=0;editorButtons();
  }
  function recallEdit(backward=true) {
    if (!editor || stroke) return;
    const stack=backward?editor.undo:editor.redo;
    if (!stack.length) return;
    (backward?editor.redo:editor.undo).push(snapshotEdit());
    const state=stack.pop();
    turns=state.turns;editor.marks=state.marks;ratio=state.ratio;editor.vertical=state.vertical;
    editor.rect={...state.rect}; if (crop) crop={...state.rect};
    fitToWindow();editorButtons();renderInk();
  }
  function startEditing(asCrop=false) {
    if (editor) {if (asCrop) beginCrop(); else drawingMode();return;}
    if (!current || chosen.video || !chosen.w || !current.naturalWidth) return;
    stopSlides();closeMenu();fullScreen(false);setCompare();
    if (infoOpen) toggleInfo();
    editor={tool:'pen',marks:[],undo:[],redo:[],color:swatches.Red,rect:whole(),vertical:pictureSize(chosen,turns).h>pictureSize(chosen,turns).w};
    ratio=0;editor.initial=snapshotEdit();
    op.classList.add('editing');op.setAttribute('aria-label','OpenPhotos photo editor');
    const edge=Math.max(chosen.w,chosen.h);
    thickness.max=clamp(Math.round(edge/22),24,256);
    thickness.value=clamp(Math.round(edge/220),2,64);
    const resolution=Math.min(1,2700/edge);
    drawing.width=Math.max(1,Math.round(chosen.w*resolution));drawing.height=Math.max(1,Math.round(chosen.h*resolution));
    drawing.hidden=false;chooseTool('pen');showStripRow();fitToWindow();renderInk();editorButtons();
    if (asCrop) beginCrop();
    close.focus({preventScroll:true});
  }
  function finishEditing(undo=true) {
    if (!editor) return;
    if (undo) turns=editor.initial.turns;
    cancelAnimationFrame(inkFrame);inkFrame=0;stroke=null;
    editor=null;crop=null;cropDrag=null;ratio=0;
    drawing.hidden=true;drawing.width=1;drawing.height=1;
    cropZone.hidden=true;$('.op-crop-bar').hidden=true;
    op.classList.remove('editing','cropping');op.setAttribute('aria-label','OpenPhotos viewer');
    showStripRow();fitToWindow();
    if (activeStage()) byCmd('edit').focus({preventScroll:true});
  }
  function requestDiscard(after) {
    if (!dirtyEdit()) {finishEditing();after?.();return;}
    discardAction=()=>{finishEditing();after?.();};
    setPrompt(true);
  }
  function drawingMode() {
    if (!editor) return;
    if (crop) editor.rect={...crop};
    crop=null;cropDrag=null;
    op.classList.remove('cropping');cropZone.hidden=true;$('.op-crop-bar').hidden=true;
    editorButtons();layoutImage();
  }
  function turnEdited(dir=1) {
    if (!editor || stroke) return;
    const old=snapshotEdit();
    const {x,y,w,h}=old.rect;
    editor.rect=dir>0?{x:1-y-h,y:x,w:h,h:w}:{x:y,y:1-x-w,w:h,h:w};
    if (crop) crop={...editor.rect};
    editor.vertical=!editor.vertical;
    turns=(turns+dir+4)%4;
    fitToWindow();commitEdit(old);editorButtons();
  }
  function inkPath(mark) {
    const p=new Path2D(),a=mark.points[0],b=mark.points.at(-1);
    const dx=b.x-a.x,dy=b.y-a.y;
    if (mark.tool==='box') p.rect(a.x,a.y,dx,dy);
    else if (mark.tool==='oval') p.ellipse((a.x+b.x)/2,(a.y+b.y)/2,Math.abs(dx/2),Math.abs(dy/2),0,0,Math.PI*2);
    else if (mark.tool==='arrow') {
      const theta=Math.atan2(dy,dx);
      const size=Math.min(Math.hypot(dx,dy)*.44,mark.width*5.7);
      p.moveTo(a.x,a.y);p.lineTo(b.x,b.y);
      for (const delta of [-.57,.57]) {
        p.moveTo(b.x,b.y);p.lineTo(b.x-size*Math.cos(theta+delta),b.y-size*Math.sin(theta+delta));
      }
    } else {
      p.moveTo(a.x,a.y);
      if (mark.points.length===1) p.lineTo(a.x+.001,a.y);
      for (let k=1;k<mark.points.length-1;k++) {
        const q=mark.points[k],r=mark.points[k+1];
        p.quadraticCurveTo(q.x,q.y,(q.x+r.x)/2,(q.y+r.y)/2);
      }
      p.lineTo(b.x,b.y);
    }
    return p;
  }
  function paintInk(context,mark) {
    context.lineCap='round';context.lineJoin='round';
    context.globalAlpha=mark.tool==='marker'?.43:1;
    context.strokeStyle=mark.color;context.lineWidth=mark.width;
    context.stroke(mark.path || inkPath(mark));
  }
  function renderInk() {
    if (!editor) return;
    const ctx=drawing.getContext('2d');
    ctx.clearRect(0,0,drawing.width,drawing.height);ctx.save();
    ctx.scale(drawing.width/chosen.w,drawing.height/chosen.h);
    editor.marks.forEach(mark=>paintInk(ctx,mark));
    if (stroke && stroke.tool!=='eraser') paintInk(ctx,stroke);
    ctx.restore();
  }
  function queueInk() {
    if (!inkFrame) inkFrame=requestAnimationFrame(()=>{inkFrame=0;renderInk();});
  }
  function inkPoint(event) {
    const r=drawing.getBoundingClientRect();
    const x=(event.clientX-r.left)/r.width,y=(event.clientY-r.top)/r.height;
    const uv=[[x,y],[y,1-x],[1-x,1-y],[1-y,x]][turns];
    return {x:clamp(uv[0],0,1)*chosen.w,y:clamp(uv[1],0,1)*chosen.h};
  }
  function eraseMark(point) {
    const ctx=drawing.getContext('2d');ctx.save();
    ctx.lineJoin=ctx.lineCap='round';
    for (let k=editor.marks.length-1;k>=0;k--) {
      const mark=editor.marks[k];ctx.lineWidth=mark.width+16/(scale??fitted);
      if (ctx.isPointInStroke(mark.path,point.x,point.y)) {
        editor.marks=editor.marks.filter((m,j)=>j!==k);break;
      }
    }
    ctx.restore();
  }
  function updateStroke(event) {
    if (!editor || !stroke || stroke.id!==event.pointerId) return;
    const point=inkPoint(event);
    if (stroke.tool==='eraser') eraseMark(point);
    else {
      if (['pen','marker'].includes(stroke.tool)) {
        const last=stroke.points.at(-1);
        if (!last || Math.hypot(last.x-point.x,last.y-point.y)>.25) stroke.points.push(point);
      } else stroke.points[stroke.points.length?1:0]=point;
    }
    queueInk();
  }
  drawing.addEventListener('pointerdown',event=>{
    if (!editor || crop || stroke || !event.isPrimary || event.button!==0) return;
    if (event.pointerType!=='touch') event.preventDefault();
    drawing.setPointerCapture(event.pointerId);
    stroke={id:event.pointerId,tool:editor.tool,width:inkSize(),points:[],color:editor.color,before:snapshotEdit()};
    updateStroke(event);
  });
  drawing.addEventListener('pointermove',updateStroke);
  drawing.addEventListener('touchmove',event=>{
    if (event.cancelable && stroke) event.preventDefault();
  },{passive:false});
  drawing.addEventListener('pointerup',event=>{
    if (!stroke || stroke.id!==event.pointerId || !editor) return;
    updateStroke(event);
    const {tool,width,points,color,before}=stroke;
    if (tool!=='eraser' && (points.length>1 || tool==='pen' || tool==='marker')) {
      const mark={tool,width,points,color};
      mark.path=inkPath(mark);
      editor.marks=[...editor.marks,mark];
    }
    stroke=null;commitEdit(before);queueInk();
  });
  drawing.addEventListener('lostpointercapture',event=>{
    if (!stroke || stroke.id!==event.pointerId || !editor) return;
    editor.marks=stroke.before.marks;stroke=null;queueInk();
  });
  drawing.addEventListener('wheel',event=>{
    if (!editor || crop) return;
    event.preventDefault();zoomTo((scale??fitted)*Math.exp(-clamp(event.deltaY*(event.deltaMode===1?18:1),-300,300)*.00165),event);
  },{passive:false});
  function editorShortcut(event) {
    if (!editor) return false;
    const key=event.key.toLowerCase(),mod=event.ctrlKey||event.metaKey;
    if (event.target===thickness && ['arrowright','arrowleft','arrowup','arrowdown','home','end'].includes(key)) return true;
    if (mod) {
      if (!['z','y','s','c','e'].includes(key)) return true;
      event.preventDefault();
      if (key==='z'||key==='y') recallEdit(key==='z'&&!event.shiftKey);
      else if (key==='s') exportCopy();
      else if (key==='c') exportCopy(true);
      return true;
    }
    if (key==='enter' && event.target!==close && event.target.matches('button:focus-visible')) return true;
    if (key==='enter') exportCopy();
    else if (key==='x') beginCrop();
    else if (key==='d') drawingMode();
    else if (key==='r' && crop && ratio>1) chooseRatio(ratio,true);
    else if (key==='r') turnEdited(event.shiftKey?-1:1);
    else if (crop && /^[1-5]$/.test(key)) chooseRatio(+$$('[data-ratio]')[+key-1].dataset.ratio);
    else if (crop && key==='0') chooseRatio(0);
    else if (['b','m','a','e','h'].includes(key)) chooseTool({b:'pen',m:'marker',a:'arrow',e:'eraser',h:'pan'}[key]);
    else if (!crop && key==='f') fitToWindow();
    else if (!crop && ['+','=','-'].includes(key)) zoomTo((scale??fitted)*(key==='-'?.8:1.25));
    else return true;
    event.preventDefault();return true;
  }

  // Window lifecycle and menus.
  function stopSlides() {
    clearInterval(slideTimer);slideTimer=0;
    setOn('slide',false);byCmd('slide').title='Slideshow (F5)';
  }
  function toggleSlides() {
    if (slideTimer) {stopSlides();return;}
    if (listing().length<2) { message('Choose a folder with at least two files.');return; }
    clearCrop();setCompare();fitToWindow();
    setOn('slide',true); byCmd('slide').title='Pause slideshow (F5)';
    slideTimer=setInterval(()=>{if (!document.hidden && activeStage() && prompt.hidden && pop.hidden) switchPhoto(1);},3200);
    message('Slideshow started');
  }
  function fullScreen(on) {
    if (on && crop) clearCrop();
    op.classList.toggle('immersive',on);
    setOn('full',on);$('.exit-full').hidden=!on;
    if (activeStage()) {showStripRow();layoutImage();}
  }
  function maximize(on=!op.classList.contains('maximized')) {
    op.classList.toggle('maximized',on);setOn('maximize',on);
    byCmd('maximize').title=on?'Restore down':'Maximize';
    byCmd('maximize').setAttribute('aria-label',byCmd('maximize').title);
    resizeApp();
  }
  function resizeApp() {
    if (!op.open || closing) return;
    if (inFolder()) layoutGallery(); else { showStripRow(); layoutImage(); }
    if (!pop.hidden && popupSource) placeMenu(popupSource);
  }
  function enterWindow() {
    dock.hidden=true;
    op.showModal();
    close.focus({preventScroll:true});
    transition(op,[{opacity:.12,translate:'0 16px',scale:'.954'},{opacity:1,translate:'0 0',scale:'1'}],285);
  }
  function startDemo(view,trigger) {
    if (closing || op.open) return;
    rest();returnTo=trigger || photoAction;
    resetSources();clearFilter();
    chosen=originals[index];
    showStrip=false;infoOpen=false;info.hidden=true;setCompare();
    op.classList.remove('maximized','immersive','has-video');
    setOn('maximize',false);byCmd('maximize').title='Maximize';byCmd('maximize').setAttribute('aria-label','Maximize');
    $('.op-toast').hidden=true;
    op.dataset.view=view;album.hidden=view!=='folder';
    enterWindow();
    if (view==='folder') showFolder();
    else viewFile(chosen);
  }
  async function leaveWindow(minimize=false) {
    if (!op.open || closing) return;
    closing=true;
    stopSlides();closeMenu();setPrompt(false);
    if (current?.pause) current.pause();
    op.classList.add('leaving');
    const end=minimize?{opacity:0,translate:'-24vw 38vh',scale:'.25'}:{opacity:0,translate:'0 10px',scale:'.967'};
    await transition(op,[{opacity:1,translate:'0 0',scale:'1'},end],195);
    op.close();op.classList.remove('leaving');closing=false;
    dock.hidden=!minimize;
    if (!minimize) {
      clearCrop();fullScreen(false);setCompare();mat.replaceChildren();current=null;
      tiles.replaceChildren();$('.op-frames').replaceChildren();resetSources();
    }
    const origin=returnTo?.classList.contains('print') ? prints[index] : returnTo;
    if (origin && origin.isConnected) origin.focus({preventScroll:true});
  }
  dock.addEventListener('click',()=>{
    if (op.open || closing) return;
    rest(); enterWindow();
    if (sample(chosen)) choose(chosen);
    if (inFolder()) drawGallery(true); else resizeApp();
  });
  function closeMenu(refocus=false) {
    if (pop.hidden) return;
    pop.hidden=true; pop.replaceChildren();
    if (!popupSource) return;
    keyed(popupSource,'expanded',false);
    if (refocus) popupSource.focus({preventScroll:true});
    popupSource=null;
  }
  function placeMenu(anchor) {
    const b=$('.op-window').getBoundingClientRect(),r=anchor.getBoundingClientRect();
    const scaleX=b.width/op.clientWidth,scaleY=b.height/op.clientHeight;
    const left=(r.right-b.left)/scaleX-pop.offsetWidth;
    const top=(r.bottom-b.top)/scaleY+6;
    pop.style.left=px(clamp(left,8,op.clientWidth-pop.offsetWidth-8));
    pop.style.top=px(clamp(top,5,op.clientHeight-pop.offsetHeight-6));
  }
  function openMenu(cmd,viaKeyboard=false) {
    const anchor=byCmd(cmd);
    if (popupSource===anchor) {closeMenu(true);return;}
    closeMenu();
    popupSource=anchor;
    keyed(anchor,'expanded',true);
    pop.classList.toggle('sort-menu',cmd==='sort');
    const add=(icon,label,action,key='')=>{
      const button=makeButton('menu-item',label);
      button.append(icon?symbol(icon):el('span','menu-space'),el('span','',label));
      if (key) button.append(el('kbd','',key));
      button.addEventListener('click',()=>{
        closeMenu(true);
        if (typeof action==='function') action(); else run(action);
      });
      pop.append(button);
    };
    const line=()=>pop.append(el('hr'));
    if (cmd==='sort') {
      ['Name','Size','Type'].forEach(choice=>add(order===choice?'Check':'',choice,()=>{
        order=choice; drawGallery();scroll.scrollTop=0;
      }));
      line();add(reverse?'Check':'','Reverse order',()=>{reverse=!reverse;drawGallery();scroll.scrollTop=0;});
    } else {
      add('Photo','Open files…','open-files');
      if ('webkitdirectory' in $('#op-directory')) add('Folder','Open folder…','open-folder');
      if (files!==originals) add('Gallery','Sample pictures','samples');
      if (removed.length) add('Replay','Undo removal','undo','Ctrl+Z');
      if (!inFolder()) {
        line();
        if (!chosen.video && current && !crop) {
          add('Compare',comparison?'Stop comparing':'Compare photos','compare','C');
          add('Fit','Fit to window','fit','F');
          add('Export','Save a copy','save');
        }
        if (!crop) {
          if (listing().length>1) add(slideTimer?'Pause':'Slide',slideTimer?'Pause slideshow':'Slideshow','slide','F5');
          add('Full','Full screen','full','F11');
        }
        add('Info',infoOpen?'Hide file info':'File info','info','I');
        if (getComputedStyle(byCmd('trash')).display==='none') add('Delete','Remove from demo','trash','Del');
      } else {
        line();add('Search','Search by name',()=>search.focus(),'Ctrl+F');
      }
    }
    pop.hidden=false;placeMenu(anchor);
    animate(pop,[{opacity:0,translate:'0 -5px'},{opacity:1,translate:'0 0'}],145);
    if (viaKeyboard) one('button',pop).focus({preventScroll:true});
  }
  function setPrompt(on) {
    if (on) {
      stopSlides();closeMenu();
      $('#op-prompt-title').textContent=discardAction?'Discard changes?':'Remove from this demo?';
      one('p',prompt).textContent=discardAction?'Your edits haven’t been saved. The original photo will stay unchanged.':'Only the preview changes. The original file stays untouched.';
      byCmd('confirm-remove').textContent=discardAction?'Discard':'Remove';
      byCmd('cancel-remove').textContent=discardAction?'Keep editing':'Cancel';
    } else discardAction=null;
    const focused=prompt.contains(document.activeElement);
    prompt.hidden=!on;
    for (const child of $('.op-window').children) if (child!==prompt) child.inert=on;
    if (on) byCmd('cancel-remove').focus({preventScroll:true});
    else if (focused && op.open) close.focus({preventScroll:true});
  }
  function removeCurrent() {
    setPrompt(false);
    const before=listing(), i=before.indexOf(chosen);
    removed.push(chosen);clearCrop();setCompare();
    const next=listing();
    chosen=next[Math.min(i,next.length-1)] || library()[0];
    if (next.length && chosen) viewFile(chosen); else showFolder();
    message('Removed from the demo. Undo in More options.');
  }
  function undoRemove() {
    if (!removed.length) return;
    const file=removed.pop();
    if (!chosen) chosen=file;
    if (inFolder()) {clearFilter();drawGallery(true);}
    else {
      if (!listing().includes(file)) clearFilter();
      viewFile(file);
    }
    message('Restored to the demo.');
  }
  function toggleFilter(value) {
    filter=value;scroll.scrollTop=0;drawGallery(false,false);
  }
  function changeTileSize(dir) {
    const previous=columns;
    do {
      tileSize=clamp(tileSize+dir*12,138,330); layoutGallery();
    } while (columns===previous && tileSize>138 && tileSize<330);
    locate($(".tile[aria-current=true]"));
  }
  function run(cmd,keyboard=false) {
    if (closing || !op.open) return;
    if (!prompt.hidden && !['confirm-remove','cancel-remove'].includes(cmd)) return;
    if (!['more','sort','edit'].includes(cmd)) closeMenu();
    switch (cmd) {
      case 'home':case 'close':if (editor) requestDiscard(()=>leaveWindow());else leaveWindow();break;
      case 'minimize':leaveWindow(true);break;
      case 'maximize':maximize();break;
      case 'gallery':showFolder();break;
      case 'view': {
        const rows=listing(), file=document.activeElement?.file || (rows.includes(chosen)?chosen:rows[0]);
        if (file) viewFile(file);
        else if (library().length) {clearFilter();viewFile(chosen || library()[0]);}
        else message('Undo a removal or open more photos.');
        break;
      }
      case 'more':case 'sort':openMenu(cmd,keyboard);break;
      case 'edit':startEditing();break;
      case 'cancel-edit':requestDiscard();break;
      case 'undo-edit':recallEdit(true);break;
      case 'redo-edit':recallEdit(false);break;
      case 'copy-edit':exportCopy(true);break;
      case 'draw':drawingMode();break;
      case 'crop-mode':beginCrop();break;
      case 'turn':turnEdited();break;
      case 'swap':chooseRatio(ratio,true);break;
      case 'editor-fit':fitToWindow();break;
      case 'clear-ink': {
        const before=snapshotEdit();editor.marks=[];commitEdit(before);renderInk();break;
      }
      case 'info':toggleInfo();break;
      case 'favorite':toggleFavorite(chosen);break;
      case 'all-favorites':toggleFilter(filter==='favorites'?'all':'favorites');break;
      case 'clear-search':search.value='';drawGallery();search.focus();break;
      case 'clear':clearFilter();drawGallery();if (!library().length) undoRemove();else $("[data-filter=all]").focus();break;
      case 'larger':case 'smaller':changeTileSize(cmd==='larger'?1:-1);break;
      case 'trash':setPrompt(true);break;
      case 'confirm-remove': {
        if (discardAction) {const action=discardAction;setPrompt(false);action();}
        else removeCurrent();
        break;
      }
      case 'cancel-remove':setPrompt(false);break;
      case 'undo':undoRemove();break;
      case 'strip':showStrip=!showStrip;showStripRow();layoutImage();break;
      case 'prev':case 'next':switchPhoto(cmd==='next'?1:-1);break;
      case 'fit':fitToWindow(true);break;
      case 'actual':zoomTo(1);break;
      case 'minus':case 'plus':zoomTo((scale??fitted)*(cmd==='plus'?1.25:.8));break;
      case 'rotate':rotatePhoto();break;
      case 'compare':comparePhotos();break;
      case 'crop':beginCrop();break;
      case 'reset-crop':chooseRatio(0);break;
      case 'save':case 'export-crop':exportCopy();break;
      case 'full':fullScreen(!op.classList.contains('immersive'));break;
      case 'slide':toggleSlides();break;
      case 'open-video':$('#op-video').click();break;
      case 'open-files':$('#op-files').click();break;
      case 'open-folder':('webkitdirectory' in $('#op-directory')?$('#op-directory'):$('#op-files')).click();break;
      case 'samples':useCollection(originals,'Pictures');break;
    }
  }

  // Local files are explicitly picked by the visitor. No upload or persistence.
  let localID=0;
  function resetSources() {
    if (files!==originals) {
      for (const file of files) {URL.revokeObjectURL(file.url);favorites.delete(file.id);}
    }
    removed.length=0; files=originals; directory='Pictures';chosen=originals[index];
  }
  function useCollection(items,label,single=false) {
    stopSlides();clearCrop();setCompare();fullScreen(false);
    mat.replaceChildren();tiles.replaceChildren();$('.op-frames').replaceChildren();current=null;
    resetSources();clearFilter();
    files=items;directory=label;
    chosen=items===originals?originals[index]:listing()[0];
    if (single) viewFile(chosen); else {showFolder();scroll.scrollTop=0;}
  }
  function readFiles(list,label,single) {
    if (!op.open) return;
    const entries=list.filter(file=>/^(image|video)\//.test(file.type));
    if (!entries.length) {message('Choose photos or videos supported by your browser.');return;}
    const items=entries.map(file=>({
      id:'local-'+(++localID),name:file.name,bytes:file.size,
      url:URL.createObjectURL(file),video:file.type.startsWith('video/')
    }));
    useCollection(items,label,single && items.length===1);
  }
  for (const field of [$('#op-directory'),$('#op-files'),$('#op-video')]) {
    field.addEventListener('change',()=>{
      const list=Array.from(field.files);
      if (list.length) readFiles(list,list[0].webkitRelativePath?.split('/')[0] || 'Pictures',field.id!=='op-directory');
      field.value='';
    });
  }
  op.addEventListener('dragover',event=>{if (event.dataTransfer.types.includes('Files')) event.preventDefault();});
  op.addEventListener('drop',event=>{
    event.preventDefault();
    if (prompt.hidden) {
      const dropped=Array.from(event.dataTransfer.files);
      const open=()=>readFiles(dropped,'Pictures',true);
      if (editor) requestDiscard(open);else open();
    }
  });

  // Capture a gesture only when it is horizontal. The browser still handles
  // vertical scrolling and pinch zoom, including gestures that begin on a print.
  let drag = null;
  let suppressClick = false;
  function endDrag(event, cancelled = false) {
    if (!drag || drag.id !== event.pointerId) return;
    const state = drag;
    const surface = state.surface;
    drag = null;
    surface.classList.remove('dragging');
    surface.style.removeProperty('--drag');
    if (!state.horizontal) return;
    if (surface.hasPointerCapture(event.pointerId)) surface.releasePointerCapture(event.pointerId);
    suppressClick = !cancelled;
    const travel = cancelled ? 0 : event.clientX - state.x;
    const speed = state.velocity * Math.exp(-Math.max(0,event.timeStamp-state.time)/90);
    const step = -Math.sign(travel);
    const threshold = Math.min(42, innerWidth*.085);
    const moved = !cancelled && (Math.abs(travel) >= threshold ||
      (Math.abs(travel) > 15 && Math.abs(speed) > 1.15));

    let next = state.startTarget;
    if (moved) {
      const snapped = Math.round(track.x + clamp(speed*.095,-.32,.32));
      const origin = Math.round(state.start);
      next = snapped === origin ? origin + step : snapped;
    }
    track.velocity = clamp(speed,-3.8,3.8);
    if (!moved || Math.sign(next-track.x) !== Math.sign(track.velocity)) track.velocity = 0;
    select(next);
  }
  for (const surface of [fan]) {
    surface.addEventListener('pointerdown', event => {
      suppressClick = false;
      if (!event.isPrimary || event.button !== 0 || closing) return;
      drag = {
        surface, id:event.pointerId, x:event.clientX, y:event.clientY,
        lastX:event.clientX, time:event.timeStamp, velocity:0, shift:0, horizontal:false,
        stride:Math.max(1,prints[0].offsetWidth * 1.04)
      };
    });
    surface.addEventListener('pointermove', event => {
      if (!drag || drag.id !== event.pointerId || surface !== drag.surface) return;
      const dx = event.clientX - drag.x;
      const dy = event.clientY - drag.y;
      if (!drag.horizontal) {
        if (Math.abs(dx)<7 || Math.abs(dx)<Math.abs(dy)*1.25) return;
        drag.horizontal = true;
        surface.setPointerCapture(event.pointerId);
        if (surface === fan) {
          cancelAnimationFrame(track.frame);
          track.frame = 0;
          drag.start = track.x;
          drag.startTarget = track.target;
        }
        surface.classList.add('dragging');
      }
      const elapsed = Math.max(5,event.timeStamp - drag.time);
      const speed = (drag.lastX-event.clientX) * 1000 / (elapsed*drag.stride);
      drag.velocity = drag.velocity*.52 + .48*clamp(speed,-6,6);
      drag.lastX = event.clientX;
      drag.time = event.timeStamp;
      if (surface === fan) {
        track.x = drag.start - dx/drag.stride;
        paint();
      } else {
        drag.shift = clamp(dx*.68,-170,170);
        surface.style.setProperty('--drag', drag.shift + 'px');
      }
    });
    surface.addEventListener('touchmove', event => {
      if (event.cancelable && event.touches.length === 1 && drag?.horizontal) event.preventDefault();
    }, {passive:false});
    surface.addEventListener('pointercancel', event => endDrag(event,true));
    surface.addEventListener('lostpointercapture', event => {
      if (event.target === surface) endDrag(event,true);
    });
  }
  window.addEventListener('pointerup', event => endDrag(event));
  fan.addEventListener('click', event => {
    if (suppressClick && event.detail) {suppressClick = false; return;}
    const button = event.target.closest('.print');
    if (!button) return;
    const position = Number(button.dataset.pos);
    if (position === index) {startDemo('photo',button); return;}
    select(track.target + distance(position-index));
  });

  function reelAction(kind) {
    if (kind==='favorite') { toggleFavorite(originals[index]); return; }
    select(track.target+(kind==='prev'?-1:1));
  }
  $$('[aria-expanded]').forEach(button=>button.setAttribute('aria-controls','op-options'));
  pop.id='op-options';
  for (const button of all('.hero [data-do]')) button.addEventListener('click',()=>reelAction(button.dataset.do));
  photoAction.addEventListener('click',()=>startDemo('photo',photoAction));
  folderAction.addEventListener('click',()=>startDemo('folder',folderAction));
  search.addEventListener('input',()=>{scroll.scrollTop=0;drawGallery();});
  op.addEventListener('pointerdown',event=>{
    if (!pop.hidden && !pop.contains(event.target) && !popupSource?.contains(event.target)) closeMenu();
  });
  op.addEventListener('click',event=>{
    if (closing) return;
    if (event.target===op) {escapeDemo();return;}
    const button=event.target.closest('button');
    if (!button || button.disabled) return;
    if (button.dataset.cmd) run(button.dataset.cmd,!event.detail);
    else if (button.hasAttribute('data-filter')) toggleFilter(button.dataset.filter);
    else if (button.hasAttribute('data-ratio')) chooseRatio(+button.dataset.ratio);
    else if (button.dataset.tool) chooseTool(button.dataset.tool);
  });
  $('.op-top').addEventListener('dblclick',event=>{
    if (!event.target.closest('button') && byCmd('maximize').offsetWidth) maximize();
  });
  function escapeDemo() {
    if (!prompt.hidden) setPrompt(false);
    else if (!pop.hidden) closeMenu(true);
    else if (editor) requestDiscard();
    else if (op.classList.contains('immersive')) fullScreen(false);
    else if (inFolder() && search.value) run('clear-search');
    else if (slideTimer) stopSlides();
    else if (!inFolder() && infoOpen) toggleInfo();
    else if (!inFolder() && comparison) comparePhotos();
    else leaveWindow();
  }
  op.addEventListener('cancel',event=>{event.preventDefault();escapeDemo();});
  document.addEventListener('keydown',event=>{
    if (event.defaultPrevented || closing || event.altKey || drag?.horizontal || captures.open) return;
    if (navigation.classList.contains('open')) {
      if (event.key==='Escape') {setMenu(false);menuToggle.focus();}
      return;
    }
    const key=event.key.toLowerCase(), mod=event.ctrlKey||event.metaKey;
    if (!op.open) {
      if (mod || event.shiftKey) return;
      const r=fan.getBoundingClientRect();
      if (r.bottom < 0 || r.top > innerHeight || (!hero.contains(event.target) && event.target!==document.body && event.target!==document.documentElement)) return;
      if (key==='arrowright' || key==='arrowleft') {
        event.preventDefault();reelAction(key==='arrowright'?'next':'prev');
      } else if (key==='a' && !event.repeat) reelAction('favorite');
      else if (key==='g' && !event.repeat) startDemo('folder',folderAction);
      return;
    }
    if (key==='escape') {event.preventDefault();escapeDemo();return;}
    if (!prompt.hidden) return;
    if (editorShortcut(event)) return;
    if (!pop.hidden) {
      if (key==='tab') {closeMenu();return;}
      if (['arrowdown','arrowup','home','end'].includes(key)) {
        const list=all('button',pop),at=list.indexOf(document.activeElement);
        const go=key==='home'?0:key==='end'?list.length-1:(at+(key==='arrowup'?-1:1)+list.length)%list.length;
        event.preventDefault();list[go].focus();return;
      }
      if (!['enter',' '].includes(key)) closeMenu();
      else return;
    }
    if (mod && inFolder() && key==='f') { event.preventDefault();search.focus();search.select();return; }
    if (event.target===search) {
      if (key==='enter') { event.preventDefault(); const first=listing()[0];if (first) viewFile(first); }
      if (key==='arrowdown' && tiles.firstElementChild) { event.preventDefault();tiles.firstElementChild.focus(); }
      return;
    }
    if (mod) {
      if (key==='l') {
        event.preventDefault();
        if (!inFolder()) showFolder();
        search.value='';toggleFilter('favorites');return;
      }
      const shortcut={o:event.shiftKey?'open-folder':'open-files',z:'undo',e:activeStage()?'edit':null,s:activeStage()?'save':null}[key];
      if (shortcut) {event.preventDefault(); if (!event.repeat) run(shortcut,true);}
      return;
    }
    if (inFolder()) {
      if (key==='g' && !event.repeat) {run('view');return;}
      if (key==='a' && !event.repeat) {
        const target=document.activeElement?.file || chosen;
        if (target && listing().includes(target)) toggleFavorite(target);
        return;
      }
      if (key==='+'||key==='='||key==='-') {event.preventDefault();run(key==='-'?'smaller':'larger');return;}
      if (!['arrowleft','arrowright','arrowdown','arrowup','home','end'].includes(key)) return;
      const shown=Array.from(tiles.children);
      if (!shown.length) return;
      const position=shown.indexOf(document.activeElement);
      const start=position===-1?Math.max(0,shown.findIndex(node=>node.file===chosen)):position;
      const to={arrowleft:start-1,arrowright:start+1,arrowdown:start+columns,arrowup:start-columns,home:0,end:shown.length-1}[key];
      event.preventDefault();
      const next=shown[clamp(to,0,shown.length-1)];
      for (const button of shown) button.tabIndex=button===next?0:-1;
      next.focus({preventScroll:true});locate(next);
      return;
    }
    if (key==='r' && event.shiftKey) {event.preventDefault();rotatePhoto(-1); return;}
    if (event.target.matches('video') && ['arrowright','arrowleft',' '].includes(key)) return;
    if (key===' ' && chosen.video && !event.target.matches('button:focus-visible')) {
      event.preventDefault();if (current?.paused) current.play().catch(()=>{});else current?.pause();return;
    }
    const action={arrowright:'next',arrowleft:'prev',g:'gallery',a:'favorite',t:'strip',i:'info',r:'rotate',
      x:'crop',c:'compare',f:'fit','1':'actual','+':'plus','=':'plus','-':'minus',delete:'trash',f5:'slide',f11:'full'}[key];
    if (action) {
      event.preventDefault();
      if (!event.repeat || ['next','prev','minus','plus'].includes(action)) run(action,true);
    }
  });

  // Wheel zoom, drag, double tap and two-finger pinch on the photo surface.
  let slideDrag=null,tapTime=0,hintTimeout=0,pinch=null;
  const pointers=new Map();
  function showEdges() {
    workspace.classList.add('hints');
    clearTimeout(hintTimeout);
    hintTimeout=setTimeout(()=>workspace.classList.remove('hints'),1750);
  }
  workspace.addEventListener('pointermove',event=>{
    if (event.pointerType!=='mouse' || !activeStage() || editor || slideDrag) return;
    const rect=workspace.getBoundingClientRect();
    if (Math.min(event.clientX-rect.left,rect.right-event.clientX)<105) showEdges();
    else workspace.classList.remove('hints');
  });
  workspace.addEventListener('pointerleave',()=>workspace.classList.remove('hints'));
  mat.addEventListener('wheel',event=>{
    if (!current || crop || chosen.video) return;
    event.preventDefault();
    zoomTo((scale??fitted)*Math.exp(-clamp(event.deltaY*(event.deltaMode===1?18:1),-300,300)*.00165),event);
  },{passive:false});
  mat.addEventListener('dblclick',event=>{
    if (!editor && !chosen.video && event.pointerType!=='touch') run('full');
  });
  const pointPair=()=>{
    const [a,b]=Array.from(pointers.values());
    return {distance:Math.max(1,Math.hypot(a.x-b.x,a.y-b.y)),clientX:(a.x+b.x)/2,clientY:(a.y+b.y)/2};
  };
  mat.addEventListener('pointerdown',event=>{
    if (!current || crop || closing || chosen.video || event.button!==0) return;
    if (event.pointerType!=='touch') event.preventDefault();
    pointers.set(event.pointerId,{x:event.clientX,y:event.clientY});
    mat.setPointerCapture(event.pointerId);
    if (pointers.size>=2) {
      slideDrag=null;pinch={...pointPair(),value:scale??fitted};mat.style.translate='';return;
    }
    slideDrag={id:event.pointerId,x:event.clientX,y:event.clientY,pan:{...pan},panning:!!editor || zoom.classList.contains('movable')};
  });
  mat.addEventListener('touchmove',event=>{
    if (event.cancelable && pointers.size && !chosen.video) event.preventDefault();
  },{passive:false});
  mat.addEventListener('pointermove',event=>{
    if (!pointers.has(event.pointerId)) return;
    pointers.set(event.pointerId,{x:event.clientX,y:event.clientY});
    if (pinch && pointers.size===2) {
      const center=pointPair();zoomTo(pinch.value*center.distance/pinch.distance,center);return;
    }
    if (!slideDrag || slideDrag.id!==event.pointerId) return;
    const x=event.clientX-slideDrag.x,y=event.clientY-slideDrag.y;
    if (Math.abs(x)+Math.abs(y)<4) return;
    if (slideDrag.panning) {
      zoom.classList.add('moving');pan={x:slideDrag.pan.x+x,y:slideDrag.pan.y+y};layoutImage();
    } else if (Math.abs(x)>Math.abs(y)) {
      zoom.classList.add('moving');
      mat.style.translate=px(clamp(x*.61,-180,180))+' 0';
    }
  });
  function releaseImage(event) {
    pointers.delete(event.pointerId);
    if (pointers.size<2) pinch=null;
    if (!slideDrag || event.pointerId!==slideDrag.id) return;
    const state=slideDrag;
    slideDrag=null;zoom.classList.remove('moving');
    const before=mat.style.translate;
    mat.style.translate='';
    if (event.type!=='pointerup') return;
    const x=event.clientX-state.x,y=event.clientY-state.y;
    if (!state.panning && Math.abs(x)>Math.max(Math.abs(y)*1.12,Math.min(48,op.clientWidth*.11))) switchPhoto(x<0?1:-1);
    else if (before) animate(mat,[{translate:before},{translate:'0 0'}],200);
    else if (!editor && Math.abs(x)+Math.abs(y)<6 && event.pointerType==='touch') {
      if (tapTime && event.timeStamp-tapTime<340) {tapTime=0;run('full');}
      else {tapTime=event.timeStamp;showEdges();}
    }
  }
  for (const type of ['pointerup','pointercancel','lostpointercapture']) mat.addEventListener(type,releaseImage);
  new ResizeObserver(resizeApp).observe($('.op-window'));
  select(index,true);

  // A full-size view of the screenshots, with no external image requests.
  const captures=one('#captures'),capturePhoto=one('.capture-photo');
  const shots=all('.capture-strip button'), shotButtons=all('.view-shot');
  let shotAt=0, shotOrigin=null, shotGesture=null;
  shotButtons.forEach((card,i)=>{
    const image=one('img',card).cloneNode(false);
    image.alt='';image.removeAttribute('width');image.removeAttribute('height');
    shots[i].append(image);
  });
  function focusShot(n,instant=false) {
    const next=(n+shots.length)%shots.length;
    const direction=(next-shotAt+shots.length)%shots.length>shots.length/2?-1:1;
    shotAt=next;
    const button=shots[next],img=one('img',button).cloneNode(false);
    img.alt=button.dataset.alt;img.loading='eager';img.draggable=false;
    capturePhoto.replaceChildren(img);
    one('.capture-name').textContent=button.dataset.name;
    one('.capture-count').textContent=(next+1)+' / '+shots.length;
    shots.forEach((item,k)=>{
      keyed(item,'pressed',k===next);
      item.tabIndex=k===next?0:-1;
    });
    const row=one('.capture-strip');
    row.scrollTo({left:button.offsetLeft-row.offsetLeft+(button.offsetWidth-row.clientWidth)/2,behavior:reduced.matches||instant?'instant':'smooth'});
    animate(img,[{opacity:.52,translate:(instant?0:direction*12)+'px 0',scale:'.987'},{opacity:1,translate:'0 0',scale:'1'}],250);
  }
  function seeShots(origin) {
    shotOrigin=origin;
    captures.showModal();
    one('.capture-close').focus({preventScroll:true});
    const active=one('.screens [role=tabpanel]:not([hidden]) button');
    focusShot(+active.dataset.shot,true);
    animate(captures,[{opacity:0,translate:'0 15px',scale:'.968'},{opacity:1,translate:'0 0',scale:'1'}],245);
  }
  [...shotButtons,one('.all-shots')].forEach(card=>card.addEventListener('click',()=>seeShots(card)));
  shots.forEach((button,k)=>button.addEventListener('click',()=>focusShot(k)));
  one('.capture-prev').addEventListener('click',()=>focusShot(shotAt-1));
  one('.capture-next').addEventListener('click',()=>focusShot(shotAt+1));
  one('.capture-close').addEventListener('click',()=>captures.close());
  captures.addEventListener('click',event=>{if (event.target===captures) captures.close();});
  captures.addEventListener('close',()=>{capturePhoto.replaceChildren();shotOrigin?.focus({preventScroll:true});});
  captures.addEventListener('keydown',event=>{
    const value={ArrowRight:shotAt+1,ArrowLeft:shotAt-1,Home:0,End:shots.length-1}[event.key];
    if (value===undefined) return;
    event.preventDefault();event.stopPropagation();
    focusShot(value);if (event.target.closest('.capture-strip')) shots[shotAt].focus({preventScroll:true});
  });
  capturePhoto.addEventListener('pointerdown',event=>{
    if (event.button!==0 || !event.isPrimary) return;
    shotGesture={x:event.clientX,y:event.clientY,id:event.pointerId};
    capturePhoto.setPointerCapture(event.pointerId);
  });
  capturePhoto.addEventListener('touchmove',event=>{
    if (!shotGesture || event.touches.length!==1 || !event.cancelable) return;
    const finger=event.touches[0];
    if (Math.abs(finger.clientX-shotGesture.x)>Math.abs(finger.clientY-shotGesture.y)) event.preventDefault();
  },{passive:false});
  capturePhoto.addEventListener('pointerup',event=>{
    if (!shotGesture || event.pointerId!==shotGesture.id) return;
    const dx=event.clientX-shotGesture.x,dy=event.clientY-shotGesture.y;
    if (Math.abs(dx)>Math.max(Math.abs(dy),32)) focusShot(shotAt+(dx>0?-1:1));
    shotGesture=null;
  });
  capturePhoto.addEventListener('pointercancel',()=>shotGesture=null);

  // Vertical feature tabs pair a keyboard shortcut with a screenshot of the app.
  const tabs = all('.feature-list [role="tab"]');
  function selectFeature(chosen) {
    for (const tab of tabs) {
      const active = tab === chosen;
      tab.setAttribute('aria-selected', String(active));
      tab.tabIndex = active ? 0 : -1;
      document.getElementById(tab.getAttribute('aria-controls')).hidden = !active;
    }
  }
  tabs.forEach((tab, k) => {
    tab.addEventListener('click', event => {
      selectFeature(tab);
      if (event.detail && matchMedia('(max-width:800px)').matches) {
        const panel=document.getElementById(tab.getAttribute('aria-controls'));
        const r=panel.getBoundingClientRect();
        if (r.top < -r.height*.32) {
          window.scrollBy({top:r.top-14,behavior:reduced.matches?'instant':'smooth'});
        }
      }
    });
    tab.addEventListener('keydown', event => {
      const next = {
        ArrowDown:(k + 1) % tabs.length, ArrowUp:(k + tabs.length - 1) % tabs.length,
        Home:0, End:tabs.length - 1
      }[event.key];
      if (next === undefined) return;
      event.preventDefault();
      selectFeature(tabs[next]);
      tabs[next].focus({preventScroll:true});
    });
  });

  // Medians of matched, non-warmup runs in docs/benchmarks/windows-11.json.
  const fixtures = [
  {
    "id": "jpeg2",
    "format": "JPEG",
    "name": "JPEG 2 MP",
    "res": "1920 × 1080",
    "n": 7,
    "ms": [
      89.18,
      313.88
    ],
    "ram": [
      40.24,
      176.66
    ],
    "timeReduction": 72,
    "ramReduction": 77
  },
  {
    "id": "jpeg24",
    "format": "JPEG",
    "name": "JPEG 24 MP",
    "res": "6000 × 4000",
    "n": 7,
    "ms": [
      102.98,
      284.65
    ],
    "ram": [
      41.03,
      185.09
    ],
    "timeReduction": 64,
    "ramReduction": 78
  },
  {
    "id": "jpeg108",
    "format": "JPEG",
    "name": "JPEG 108 MP",
    "res": "12000 × 9000",
    "n": 7,
    "ms": [
      167.3,
      282.14
    ],
    "ram": [
      43.88,
      197.77
    ],
    "timeReduction": 41,
    "ramReduction": 78
  },
  {
    "id": "png8",
    "format": "PNG",
    "name": "PNG 4K",
    "res": "3840 × 2160",
    "n": 3,
    "ms": [
      196.51,
      283.41
    ],
    "ram": [
      42.25,
      195.68
    ],
    "timeReduction": 31,
    "ramReduction": 78
  }
];
  const formats = all('.formats button');
  const metrics = all('.metric');
  const decimal = value => value.toFixed(2);
  function showResult(which) {
    const file = fixtures[which];
    formats.forEach((button,i) => button.setAttribute('aria-pressed',String(i===which)));
    one('.samples').textContent = file.res + ' px · Median of ' + file.n + ' runs per viewer';
    one('#unmatched').hidden = file.id !== 'png8';
    const scales = [
      {values:file.ms, unit:'ms', ceiling:340, word:'time'},
      {values:file.ram, unit:'MiB', ceiling:210, word:'memory'}
    ];
    scales.forEach(({values, unit, ceiling, word}, i) => {
      const compare = Math.round((1 - values[0]/values[1]) * 100);
      one('.reduction', metrics[i]).textContent = compare + '% less ' + word;
      const outputs = all('.value strong', metrics[i]);
      const bars = all('.rail div', metrics[i]);
      values.forEach((v, j) => {
        outputs[j].textContent = decimal(v) + ' ' + unit;
        bars[j].style.width = (100 * v / ceiling).toFixed(3) + '%';
      });
    });
  }
  formats.forEach((button, k) => {
    button.addEventListener('click', () => showResult(k));
    button.addEventListener('keydown', event => {
      if (!['ArrowLeft','ArrowRight'].includes(event.key)) return;
      event.preventDefault();
      const direction = event.key === 'ArrowRight' ? 1 : -1;
      const to = (k + direction + formats.length) % formats.length;
      showResult(to);
      formats[to].focus();
    });
  });
})();

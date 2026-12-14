// Minaret overlay: the minaret grows tier by tier (base, shaft, top), each tier
// sliding up out of the one below it, breathes while the adhan plays, then folds
// back down (top first) when it ends.
//
// In the desktop app (`app.withGlobalTauri: true`) it is driven by Rust events:
//   overlay://start  { prayer, durationMs }   durationMs 0 = wait for overlay://end
//   overlay://end
// and invokes `overlay_done` once the exit animation is over so Rust can hide
// the window. In a plain browser it shows demo controls instead.
(() => {
  const stage = document.getElementById('stage');
  // bottom → top
  const tiers = ['.tier--1', '.tier--2', '.tier--3'].map((s) => stage.querySelector(s));
  const tauri = window.__TAURI__;

  const HOLD_CAP_MS = 30000; // after this, dim so a long adhan isn't in the way

  const reducedMQ = matchMedia('(prefers-reduced-motion: reduce)');
  let forceReduced = false;
  const reduced = () => forceReduced || reducedMQ.matches;

  let state = 'idle'; // idle | in | holding | out
  let run = 0;        // bumps on every start/end so stale callbacks do nothing
  let anims = [];
  let timers = [];

  const later = (fn, ms) => timers.push(setTimeout(fn, ms));
  const from = (t) => getComputedStyle(t).getPropertyValue('--from').trim() || '40%';

  function reset() {
    timers.forEach(clearTimeout);
    timers = [];
    anims.forEach((a) => a.cancel());
    anims = [];
    tiers.forEach((t) => { t.style.visibility = 'hidden'; t.style.opacity = ''; });
  }

  // ---------- Minaret variants (overlay/minarets/variants.js) ----------
  const minaret = stage.querySelector('.minaret');
  const imgs = tiers.map((t) => t.querySelector('img'));
  const variants = window.AQIM_MINARETS || [];
  const tierSrc = (v, n) => `overlay/minarets/${v.name}/tier-${n}.png`;
  let lastVariant = null;

  // Preload every variant so the chosen one is ready when the adhan starts.
  variants.forEach((v) => [1, 2, 3].forEach((n) => { new Image().src = tierSrc(v, n); }));

  /** The named variant, else a random one that differs from the last shown. */
  function pickVariant(name) {
    const named = variants.find((v) => v.name === name);
    if (named) return named;
    const pool = variants.length > 1 ? variants.filter((v) => v.name !== lastVariant) : variants;
    return pool[Math.floor(Math.random() * pool.length)];
  }

  function applyVariant(v) {
    lastVariant = v.name;
    stage.dataset.variant = v.name;
    minaret.style.aspectRatio = `${v.width} / ${v.height}`;
    v.from.forEach((f, i) => minaret.style.setProperty(`--from-${i + 1}`, `${f}%`));
    imgs.forEach((img, i) => { img.src = tierSrc(v, i + 1); });
    return Promise.all(imgs.map((img) => img.decode().catch(() => {})));
  }

  function start({ prayer = '', durationMs = 0, variant = '' } = {}) {
    reset();
    const id = ++run;
    stage.className = 'stage';
    state = 'in';
    const v = pickVariant(variant);
    (v ? applyVariant(v) : Promise.resolve()).then(() => {
      if (id === run) rise(id, prayer, durationMs);
    });
  }

  function rise(id, prayer, durationMs) {
    const r = reduced();
    stage.className = 'stage is-active' + (r ? ' is-reduced' : '');
    stage.dataset.prayer = prayer;

    const steps = r
      ? [{ delay: 0, duration: 600 }, { delay: 300, duration: 600 }, { delay: 600, duration: 600 }]
      : [{ delay: 0, duration: 1100 }, { delay: 850, duration: 1200 }, { delay: 1750, duration: 1300 }];

    tiers.forEach((tier, i) => {
      const { delay, duration } = steps[i];
      const frames = r
        ? [{ transform: 'translateY(0)', opacity: 0 }, { transform: 'translateY(0)', opacity: 1 }]
        : [
            { transform: `translateY(${from(tier)})` },
            { transform: 'translateY(-1.5%)', offset: 0.8 },
            { transform: 'translateY(0)' },
          ];
      // A tier only becomes visible when its turn comes: before that, the tier
      // below may not be up yet to hide it.
      later(() => {
        if (id !== run) return;
        tier.style.visibility = 'visible';
        anims.push(tier.animate(frames, { duration, easing: 'cubic-bezier(.2,.8,.2,1)', fill: 'forwards' }));
      }, delay);
    });

    const last = steps[steps.length - 1];
    later(() => {
      if (id !== run) return;
      state = 'holding';
      stage.classList.add('is-holding');
    }, last.delay + last.duration);

    if (durationMs > HOLD_CAP_MS) later(() => stage.classList.add('is-dimmed'), HOLD_CAP_MS);
    if (durationMs > 0) later(end, durationMs);
  }

  function end() {
    if (state === 'idle' || state === 'out') return;
    timers.forEach(clearTimeout);
    timers = [];
    const id = ++run;
    state = 'out';
    stage.classList.remove('is-holding');

    // Freeze every tier where it is (some may still be rising).
    anims.forEach((a) => {
      try { a.commitStyles(); } catch { /* not rendered */ }
      a.cancel();
    });
    anims = [];

    const r = reduced();
    const top = [...tiers].reverse().filter((t) => t.style.visibility === 'visible');
    const finished = top.map((tier, i) => {
      const frames = r ? [{ opacity: 0 }] : [{ transform: `translateY(${from(tier)})` }];
      const a = tier.animate(frames, {
        duration: r ? 400 : 650,
        delay: i * (r ? 100 : 450),
        easing: 'cubic-bezier(.5,0,.75,0)',
        fill: 'forwards',
      });
      anims.push(a);
      // Hide it once folded away: it is only covered while the tier below stays up.
      return a.finished.then(() => { if (id === run) tier.style.visibility = 'hidden'; });
    });

    Promise.all(finished)
      .then(() => {
        if (id !== run) return;
        reset();
        tiers.forEach((t) => t.removeAttribute('style'));
        stage.className = 'stage';
        state = 'idle';
        tauri?.core?.invoke('overlay_done').catch(() => {});
      })
      .catch(() => {}); // interrupted by a new start()
  }

  window.aqimOverlay = { start, end };

  if (tauri?.event) {
    tauri.event.listen('overlay://start', (e) => start(e.payload));
    tauri.event.listen('overlay://end', () => end());
    return;
  }

  // ---------- Browser prototype ----------
  const demo = document.getElementById('demo');
  demo.hidden = false;
  const $ = (id) => document.getElementById(id);
  variants.forEach((v) => $('demo-variant').add(new Option(v.name, v.name)));
  $('demo-start').addEventListener('click', () =>
    start({
      prayer: 'isha',
      durationMs: Number($('demo-duration').value),
      variant: $('demo-variant').value,
    })
  );
  $('demo-end').addEventListener('click', end);
  $('demo-reduced').addEventListener('change', (e) => { forceReduced = e.target.checked; });
})();

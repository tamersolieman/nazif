const $ = (s, e = document) => e.querySelector(s)
const win = $('#win'), stage = $('#stage'), top_ = $('#top')
const store = { get: (k, d) => { try { return localStorage.getItem('nz-' + k) || d } catch { return d } }, set: (k, v) => { try { localStorage.setItem('nz-' + k, v) } catch {} } }
let lang = store.get('lang', 'en'), theme = store.get('theme', 'dark'), page = 'home', view = 'main'
const L = (en, ar) => lang === 'ar' ? ar : en
const gb = n => n >= 1 ? `${n.toFixed(1)} GB` : `${Math.round(n * 1000)} MB`
const num = s => `<bdi dir="ltr">${s}</bdi>`
const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches

// Sky colours per section: [deep, mid, glow, glow, action light, action deep]
const SKY = {
  dark: {
    home: ['#0b1538', '#1d3a78', '#3f6fd0', '#106a78', '#63c6ff', '#2a62c9'], cleanup: ['#04241f', '#0c5142', '#2f9a6a', '#4d7a17', '#5fe0a8', '#0f8f68'],
    privacy: ['#2a0620', '#66123f', '#b23474', '#5a1e7a', '#ff86b4', '#b52a68'], performance: ['#2b1004', '#6e3110', '#c4661d', '#8c2a35', '#ffbc5c', '#d0621c'],
    apps: ['#07103a', '#14297a', '#3b57d6', '#4a1f93', '#8aa6ff', '#3a52cf'], files: ['#022529', '#05555d', '#0f919a', '#10517a', '#62dde0', '#0c8793'],
    space: ['#0e0626', '#2b1462', '#6334bd', '#1b2f80', '#b693ff', '#6a3cc9'], tools: ['#0c111d', '#242f47', '#50658f', '#2a4a5c', '#a8bbdd', '#4d628c'],
    log: ['#0a1526', '#19304f', '#2f5d86', '#6a4a17', '#ffcf78', '#b87c22'],
  },
  light: {
    home: ['#dceeff', '#f6fbff', '#a9d8ff', '#bff0e4', '#63b4ff', '#2a62c9'], cleanup: ['#d9f5e6', '#f7fdf6', '#a4ecc6', '#e2f4a8', '#3fd098', '#0d7d5b'],
    privacy: ['#ffe1ee', '#fff7fa', '#ffb9d5', '#e3ccff', '#ff74a8', '#b52a68'], performance: ['#ffe9cf', '#fffaf2', '#ffd08c', '#ffc2b8', '#ffab45', '#c65612'],
    apps: ['#e1e8ff', '#f8f9ff', '#b7c7ff', '#dac4ff', '#7293ff', '#324ac4'], files: ['#d7f5f6', '#f5fdfd', '#9fe6e8', '#b9dcff', '#3cc9cf', '#08737e'],
    space: ['#ece2ff', '#faf8ff', '#cdb0ff', '#bccaff', '#a578ff', '#5a2eb5'], tools: ['#e5ebf5', '#fafbfd', '#c2d0ea', '#c3e2e8', '#8aa0c8', '#445780'],
    log: ['#e4eefb', '#fffdf8', '#bcd7f5', '#ffe2a6', '#f0b045', '#a86d12'],
  },
}
function sky() {
  const c = SKY[theme][page], layers = document.querySelectorAll('.bgl'), on = $('.bgl.on'), next = on === layers[0] ? layers[1] : layers[0]
  c.forEach((v, i) => { next.style.setProperty('--c' + i, v); win.style.setProperty('--c' + i, v) })
  on.classList.remove('on'); next.classList.add('on')
}

const NAV = [['home', 'Home', 'الرئيسية'], ['cleanup', 'Cleanup', 'التنظيف'], ['privacy', 'Privacy', 'الخصوصية'], ['performance', 'Speed', 'الأداء'], ['apps', 'Apps', 'التطبيقات'], ['files', 'Files', 'الملفات'], ['space', 'Space', 'المساحة'], ['tools', 'Tools', 'الأدوات'], ['log', 'History', 'السجل']]
const navName = k => { const n = NAV.find(n => n[0] === k); return L(n[1], n[2]) }

// Made-up data for the prototype.
const G = (key, icon, en, ar, sub, rows) => ({ key, icon, en, ar, sub, rows: rows.map(([en, ar, path, size, on = true]) => ({ en, ar, path, size, on })) })
const DATA = () => ({
  cleanup: [
    G('junk', 'cleanup', 'System junk', 'مخلفات النظام', ['caches, logs, temporary files', 'ذاكرة مؤقتة وسجلات وملفات مؤقتة'], [['App caches', 'ذاكرة التطبيقات المؤقتة', '~/Library/Caches', 7.4], ['Xcode build data', 'ملفات بناء Xcode', '~/Library/Developer/Xcode', 2.1], ['User logs', 'سجلات المستخدم', '~/Library/Logs', .94], ['Temporary files', 'ملفات مؤقتة', '/private/var/folders', .76], ['Old installers', 'ملفات تثبيت قديمة', '~/Downloads/*.dmg', 1.8, false]]),
    G('ai', 'space', 'AI clutter', 'مخلفات الذكاء الاصطناعي', ['caches and local models', 'ذاكرة مؤقتة ونماذج محلية'], [['AI app caches', 'ذاكرة تطبيقات الذكاء', '~/Library/Caches', .83], ['Local models', 'نماذج محلية', '~/.cache/huggingface', 5.9, false]]),
    G('mail', 'apps', 'Mail attachments', 'مرفقات البريد', ['local copies only', 'النسخ المحلية فقط'], [['Downloaded attachments', 'مرفقات منزّلة', '~/Library/Containers/com.apple.mail', 1.1]]),
    G('trash', 'files', 'Trash bins', 'سلال المهملات', ['removed for good', 'تُحذف نهائياً'], [['In the Trash', 'داخل سلة المهملات', '~/.Trash', 6.3]]),
  ],
  privacy: [
    G('perm', 'privacy', 'App access', 'أذونات التطبيقات', ['apps worth a look', 'تطبيقات تستحق المراجعة'], [['Old Recorder: screen recording', 'Old Recorder: تسجيل الشاشة', '/Applications/Old Recorder.app', 0, false], ['Zoom: accessibility', 'Zoom: إمكانية الوصول', '/Applications/zoom.us.app', 0, false]]),
    G('trace', 'log', 'Browsing traces', 'آثار التصفح', ['history, cookies, recent items', 'السجل والكوكيز والعناصر الأخيرة'], [['Safari history', 'سجل Safari', '~/Library/Safari', .042], ['Chrome cache', 'ذاكرة Chrome المؤقتة', '~/Library/Caches/Google', .48], ['Recent items', 'العناصر الأخيرة', '~/Library/Application Support', .002]]),
  ],
  performance: [
    G('start', 'performance', 'Startup items', 'عناصر التشغيل', ['left by removed apps', 'بقايا تطبيقات محذوفة'], [['com.oldvpn.helper', 'com.oldvpn.helper', '/Library/LaunchAgents', 0], ['com.adobe.updater', 'com.adobe.updater', '~/Library/LaunchAgents', 0, false]]),
    G('task', 'tools', 'Maintenance', 'مهام الصيانة', ['quick system tasks', 'مهام سريعة للنظام'], [['Flush DNS cache', 'تفريغ ذاكرة DNS', 'dscacheutil', 0], ['Free up memory', 'تحرير الذاكرة', 'purge', 0]]),
  ],
  apps: [
    G('un', 'apps', 'Unused apps', 'تطبيقات مهملة', ['not opened for months', 'لم تُفتح منذ شهور'], [['Sketch', 'Sketch', '/Applications/Sketch.app', 1.89, false], ['Old Recorder', 'Old Recorder', '/Applications/Old Recorder.app', .64, false]]),
    G('left', 'cleanup', 'Leftovers', 'بقايا التطبيقات', ['from apps already gone', 'من تطبيقات حُذفت'], [['com.skype.skype', 'com.skype.skype', '~/Library/Containers', .39], ['com.example.helper', 'com.example.helper', '~/Library/Caches', .095]]),
    G('up', 'home', 'Updates', 'التحديثات', ['newer versions found', 'إصدارات أحدث متاحة'], [['Visual Studio Code 1.97', 'Visual Studio Code 1.97', 'Homebrew', .12, false], ['Rectangle 0.85', 'Rectangle 0.85', 'App feed', .01, false]]),
  ],
  files: [
    G('dupe', 'files', 'Duplicates', 'الملفات المكررة', ['one copy is always kept', 'تبقى نسخة دائماً'], [['IMG_4021.MOV', 'IMG_4021.MOV', '~/Downloads', 1.1], ['Brand-guide (1).pdf', 'Brand-guide (1).pdf', '~/Desktop', .048]]),
    G('large', 'space', 'Large and old', 'ملفات كبيرة وقديمة', ['you choose each one', 'تختار كل ملف بنفسك'], [['Ubuntu-24.04.iso', 'Ubuntu-24.04.iso', '~/Documents/VMs', 5.8, false], ['conference-4k.mov', 'conference-4k.mov', '~/Movies', 4.1, false]]),
    G('dl', 'apps', 'Old downloads', 'تنزيلات قديمة', ['untouched for months', 'لم تُلمس منذ شهور'], [['Figma-124.dmg', 'Figma-124.dmg', '~/Downloads', .21], ['webinar.mp4', 'webinar.mp4', '~/Downloads', 1.7, false]]),
  ],
})
let data = DATA()
const COPY = {
  home: ['A calm sky for your Mac', 'سماء صافية لجهازك', 'One scan checks everything. Nothing is removed until you say so.', 'فحص واحد يشمل كل شيء. لا يُحذف شيء قبل موافقتك.', 'Smart scan', 'فحص ذكي'],
  cleanup: ['Sweep away the clutter', 'اكنس الفوضى', 'Free space by removing files your Mac can live without.', 'استعد المساحة بإزالة ملفات لا يحتاجها جهازك.', 'Scan', 'افحص'],
  privacy: ['Your business stays yours', 'خصوصيتك لك وحدك', 'See who can access what, and clear your traces.', 'اعرف من يصل إلى ماذا، وامسح آثارك.', 'Check', 'راجع'],
  performance: ['A fresh breeze', 'نسمة منعشة', 'Trim what runs in the background and refresh the system.', 'خفّف ما يعمل في الخلفية وأنعش النظام.', 'Check', 'راجع'],
  apps: ['Only the apps you love', 'أبقِ ما تحب فقط', 'Remove apps completely, with everything they leave behind.', 'احذف التطبيقات كاملة مع كل ما تتركه خلفها.', 'Scan', 'افحص'],
  files: ['Tidy shelves', 'رفوف مرتبة', 'Find duplicates, big files and forgotten downloads.', 'اعثر على المكرر والكبير والمنسي من التنزيلات.', 'Scan', 'افحص'],
  space: ['See where space went', 'أين ذهبت المساحة؟', 'Every folder is a bubble. Bigger bubble, bigger folder.', 'كل مجلد فقاعة. كلما كبرت الفقاعة كبر المجلد.', 'Map it', 'ارسم'],
}
const rowsOf = k => data[k].flatMap(g => g.rows)
const picked = rows => rows.filter(r => r.on)
const sum = rows => rows.reduce((n, r) => n + r.size, 0)

// Session state per section, so a scan keeps running while you look elsewhere.
const S = {}
for (const [k] of NAV) S[k] = { st: 'idle', p: 0 }

/* ---------- history ---------- */
const day = 864e5, now = Date.now()
const H = (ago, icon, en, ar, path, size, outcome, files) => ({ t: now - ago * day, icon, en, ar, path, size, outcome, files })
const log = [
  H(.02, 'cleanup', 'App caches', 'ذاكرة التطبيقات المؤقتة', '~/Library/Caches/com.figma.Desktop', 3.2, 'trash', ['Cache.db', 'fsCachedData/', 'blobs/']),
  H(.05, 'files', 'Trash bins', 'سلة المهملات', '~/.Trash', 6.3, 'removed', ['old-video.mov', 'export-final.zip']),
  H(1.1, 'apps', 'Sketch', 'Sketch', '/Applications/Sketch.app', 1.89, 'trash', ['Sketch.app', 'Application Support/com.bohemiancoding.sketch3']),
  H(1.2, 'log', 'User logs', 'سجلات المستخدم', '~/Library/Logs', .94, 'restored', ['DiagnosticReports/', 'CoreSimulator/']),
  H(3, 'privacy', 'Chrome cache', 'ذاكرة Chrome المؤقتة', '~/Library/Caches/Google/Chrome', .48, 'removed', ['Default/Cache/']),
  H(4, 'space', 'Local models', 'نماذج محلية', '~/.cache/huggingface', 2.4, 'failed', ['hub/models--demo/']),
  H(5.5, 'files', 'Duplicates', 'ملفات مكررة', '~/Downloads/IMG_4021.MOV', 1.1, 'trash', ['IMG_4021.MOV']),
]
const OUT = { trash: ['In Trash', 'في السلة', '#5fb8ff'], removed: ['Removed', 'حُذف نهائياً', '#c9a6ff'], failed: ['Failed', 'تعذّر', '#ff7b72'], restored: ['Restored', 'استُعيد', '#62d99a'] }
let filter = 'all', query = ''
const dayName = t => { const d = Math.round((new Date().setHours(0, 0, 0, 0) - new Date(t).setHours(0, 0, 0, 0)) / day); return d === 0 ? L('Today', 'اليوم') : d === 1 ? L('Yesterday', 'أمس') : new Date(t).toLocaleDateString(lang === 'ar' ? 'ar-u-nu-latn' : 'en', { weekday: 'long', day: 'numeric', month: 'short' }) }
function entries() {
  const list = log.filter(e => (filter === 'all' || e.outcome === filter) && (e.en + e.ar + e.path).toLowerCase().includes(query.toLowerCase())).sort((a, b) => b.t - a.t)
  if (!list.length) return `<div class="center" style="position:static;padding-top:60px"><div style="width:120px;height:120px">${obj('log')}</div><p class="lead">${L('Nothing here.', 'لا شيء هنا.')}</p></div>`
  let last = '', n = 0
  return list.map(e => {
    const d = dayName(e.t), head = d !== last ? `<div class="day"><span>${last = d}</span>${num(gb(sum(list.filter(x => dayName(x.t) === d))))}</div>` : ''
    const o = OUT[e.outcome]
    return `${head}<div class="entry in" style="--i:${Math.min(n++, 8)}"><div class="line" data-act="open" tabindex="0" role="button">${obj(e.icon)}
      <div class="grow"><b>${L(e.en, e.ar)}</b><small dir="ltr" style="text-align:${lang === 'ar' ? 'right' : 'left'}">${e.path}</small></div>
      <small style="flex:none">${num(new Date(e.t).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' }))}</small>
      <span class="tag" style="--dot:${o[2]}">${L(o[0], o[1])}</span><span class="amt">${num(gb(e.size))}</span>
      <span style="width:84px;text-align:end">${e.outcome === 'trash' ? `<button class="btn" data-act="restore" data-t="${e.t}">${L('Restore', 'استعادة')}</button>` : ''}</span></div>
      <div class="files">${e.files.join('<br>')}</div></div>`
  }).join('')
}
function historyView() {
  const week = [6, 5, 4, 3, 2, 1, 0].map(d => ({ d, v: sum(log.filter(e => Math.max(0, Math.floor((now - e.t) / day)) === d && e.outcome !== 'failed' && e.outcome !== 'restored')) }))
  const max = Math.max(...week.map(w => w.v), 1), freed = week.reduce((n, w) => n + w.v, 0)
  return `<section class="stats panel in"><div style="width:96px;height:96px">${obj('log')}</div><div><div class="num"><bdi dir="ltr" data-count="${freed}">${gb(freed)}</bdi></div><div style="color:var(--tx2)">${L('cleared in the last 7 days', 'أُزيلت خلال آخر 7 أيام')}</div></div>
    <div class="bars" dir="ltr">${week.map((w, i) => `<div><i style="--i:${i};height:${Math.max(4, w.v / max * 100)}%"></i>${new Date(now - w.d * day).toLocaleDateString(lang === 'ar' ? 'ar' : 'en', { weekday: 'narrow' })}</div>`).join('')}</div>
    <p style="color:var(--tx3);font-size:13px">${L('Anything still in the Trash can be put back with one click.', 'كل ما لا يزال في السلة يمكن استعادته بضغطة.')}</p>
    <button class="btn" data-act="export" style="margin-top:auto">${L('Export history', 'تصدير السجل')}</button></section>
  <section class="history"><div class="tools in">${['all', 'trash', 'removed', 'restored', 'failed'].map(f => `<button class="chipf" data-act="filter" data-f="${f}" aria-pressed="${filter === f}">${f === 'all' ? L('All', 'الكل') : L(OUT[f][0], OUT[f][1])}</button>`).join('')}
    <input id="q" type="search" placeholder="${L('Search', 'ابحث')}" aria-label="${L('Search history', 'ابحث في السجل')}" value="${query.replace(/"/g, '&quot;')}"></div><div class="scroll">${entries()}</div></section>`
}

/* ---------- views ---------- */
const orb = (label, act, disabled) => `<div class="orbwrap"><i class="halo"></i><svg viewBox="0 0 128 128" aria-hidden="true"><path d="M8 54C4 98 34 122 66 122c36 0 58-30 55-72" fill="none" stroke="var(--tx)" stroke-width="3" stroke-linecap="round" opacity=".55"/><circle cx="118" cy="30" r="4" fill="#f0b45a"/></svg><button class="orb" data-act="${act}" ${disabled ? 'disabled' : ''}>${label}</button></div>`
const bubbles = () => [[20, 30, 46], [330, 8, 26], [346, 260, 58], [6, 280, 22], [180, -20, 16]].map(([x, y, s], i) => `<i class="bub" style="left:${x}px;top:${y}px;width:${s}px;height:${s}px;animation-delay:${-i}s"></i>`).join('')
const feats = k => (k === 'home' ? ['cleanup', 'privacy', 'performance'].map(x => [x, navName(x), L(COPY[x][2], COPY[x][3])]) : k === 'space' ? [['space', L('Read only', 'للقراءة فقط'), L('Nothing changes until you choose.', 'لا يتغير شيء قبل أن تختار.')]] : data[k].map(g => [g.icon, L(g.en, g.ar), L(...g.sub)]))
function idle(k) {
  const c = COPY[k]
  return `<div class="hero"><h1 class="in">${L(c[0], c[1])}</h1><p class="lead in" style="--i:1">${L(c[2], c[3])}</p>
    ${feats(k).map((f, i) => `<div class="feat in" style="--i:${i + 2}">${obj(f[0])}<div><b>${f[1]}</b><span>${f[2]}</span></div></div>`).join('')}</div>
    <div class="bigobj in" style="--i:2">${obj(k)}${bubbles()}</div>${orb(L(c[4], c[5]), 'scan')}`
}
const stepsOf = k => k === 'home' ? ['cleanup', 'privacy', 'performance', 'apps', 'files'].map(navName) : k === 'space' ? [L('Folders', 'المجلدات'), L('Sizes', 'الأحجام'), L('Bubbles', 'الفقاعات')] : data[k].map(g => L(g.en, g.ar))
const PATHS = ['~/Library/Caches/com.figma.Desktop', '~/Library/Logs/DiagnosticReports', '~/Downloads/Figma-124.dmg', '~/Library/Developer/Xcode/DerivedData', '/private/var/folders/zz', '~/Library/Containers/com.apple.mail', '~/Movies/conference-4k.mov', '~/.cache/huggingface/hub']
const arc = (cls) => `<svg class="arc ${cls}" viewBox="0 0 340 340" aria-hidden="true"><defs><linearGradient id="ag${cls}" x1="0" x2="1"><stop offset="0" stop-color="#fff" stop-opacity="0"/><stop offset="1" stop-color="#fff"/></linearGradient></defs><path d="M22 150C12 262 88 328 176 326c96-2 156-86 146-198" fill="none" stroke="url(#ag${cls})" stroke-width="9" stroke-linecap="round"/><circle cx="170" cy="14" r="9" fill="#f0b45a"/></svg>`
function busy(k) {
  const working = S[k].st === 'working'
  return `<div class="center"><div class="scanner in">${arc('')}${arc('b')}${obj(k)}</div>
    <div class="pct" id="pct">${num('0%')}</div><h2>${working ? L('Sweeping…', 'جارٍ الكنس…') : L('Looking through your sky…', 'نتفقد سماءك…')}</h2>
    <div class="ticker" id="tick" dir="ltr"></div>${working ? '' : `<div class="steps">${stepsOf(k).map(s => `<span class="step">${s}</span>`).join('')}</div>`}</div>`
}
const card = ({ icon, name, big, sub, i, span, row = 1, review, check }) => `<article class="card in" style="--i:${i};grid-column:span ${span};grid-row:span ${row}">${obj(icon)}
  <div class="name">${check === undefined ? '' : `<button class="check" role="checkbox" aria-label="${name}" aria-checked="${check}" data-act="cardcheck"></button>`}${name}</div>
  <div class="row"><div><div class="num">${big}</div><div class="sub">${sub}</div></div>${review ? `<button class="btn" data-act="review" data-to="${review}">${L('Review', 'راجع')}</button>` : ''}</div></article>`
const count = n => `<span dir="ltr" data-count="${n}">${gb(n)}</span>`
function result(k) {
  if (k === 'home') {
    const c = sum(picked(rowsOf('cleanup')))
    return `<div class="head in"><h2>${L('Your sky is ready to clear. Here is what we found:', 'سماؤك جاهزة للصفاء. هذا ما وجدناه:')}</h2></div><div class="bento" style="top:66px;bottom:140px">
      ${card({ icon: 'cleanup', name: navName('cleanup'), big: count(c), sub: L('safe to clean', 'آمنة للتنظيف'), i: 1, span: 2, review: 'cleanup', check: true })}
      ${card({ icon: 'privacy', name: navName('privacy'), big: num(2), sub: L('apps to look at', 'تطبيقان للمراجعة'), i: 2, span: 2, review: 'privacy', check: true })}
      ${card({ icon: 'performance', name: navName('performance'), big: num(1), sub: L('leftover startup item', 'عنصر تشغيل متبقٍ'), i: 3, span: 2, review: 'performance', check: true })}
      ${card({ icon: 'apps', name: navName('apps'), big: num(2), sub: L('updates waiting', 'تحديثان بالانتظار'), i: 4, span: 3, review: 'apps' })}
      ${card({ icon: 'files', name: navName('files'), big: count(sum(rowsOf('files'))), sub: L('duplicates and big files to review', 'مكررات وملفات كبيرة للمراجعة'), i: 5, span: 3, review: 'files' })}</div>${orb(L('Clean', 'نظّف'), 'clean')}`
  }
  const g = data[k], total = sum(rowsOf(k))
  const spans = g.length === 4 ? [[3, 2], [3, 1], [1.5, 1], [1.5, 1]] : g.length === 3 ? [[3, 2], [3, 1], [3, 1]] : [[3, 2], [3, 2]]
  const style = g.length === 4 ? 'grid-template-columns:repeat(12,1fr)' : ''
  const heads = { privacy: L('2 apps and 3 traces worth a look', 'تطبيقان و3 آثار تستحق المراجعة'), performance: L('A few things can run lighter', 'يمكن لبعض الأشياء أن تعمل بخفة أكبر') }
  return `<div class="head in"><h2>${heads[k] || L(`${num(gb(total))} found`, `وجدنا ${num(gb(total))}`)}</h2><button class="btn" data-act="review" data-to="${k}">${L('Review everything', 'راجع الكل')}</button></div>
    <div class="bento" style="${style};bottom:140px">${g.map((x, i) => card({ icon: x.icon, name: L(x.en, x.ar), big: sum(x.rows) ? count(sum(x.rows)) : num(x.rows.length), sub: L(...x.sub), i: i + 1, span: g.length === 4 ? spans[i][0] * 2 : spans[i][0], row: spans[i][1], review: k + ':' + x.key })).join('')}</div>
    ${orb(k === 'cleanup' ? L('Clean', 'نظّف') : k === 'apps' || k === 'files' ? L('Remove', 'أزل') : L('Run', 'نفّذ'), 'clean', !picked(rowsOf(k)).length)}`
}
let group = ''
function review(k) {
  const g = data[k].find(x => x.key === group) || data[k][0]
  const max = Math.max(...g.rows.map(r => r.size), .001), on = picked(rowsOf(k))
  return `<button class="btn back in" data-act="back">${L('‹ Back', 'رجوع ›')}</button><div class="topline">${navName(k)}</div>
  <aside class="side panel in">${data[k].map(x => `<button class="cat" data-act="group" data-g="${x.key}" aria-pressed="${x === g}">${obj(x.icon)}<b>${L(x.en, x.ar)}</b><bdi dir="ltr">${sum(x.rows) ? gb(sum(x.rows)) : x.rows.length}</bdi></button>`).join('')}</aside>
  <section class="list panel in" style="--i:1"><div class="line"><button class="check" role="checkbox" data-act="all" aria-label="${L('Select all', 'تحديد الكل')}" aria-checked="${g.rows.every(r => r.on)}"></button><b class="grow">${L('Select all', 'تحديد الكل')}</b><span style="color:var(--tx3)">${L(...g.sub)}</span></div>
    <div class="scroll">${g.rows.map((r, i) => `<div class="line in" style="--i:${i + 1}"><button class="check" role="checkbox" data-act="row" data-i="${i}" aria-label="${L(r.en, r.ar)}" aria-checked="${r.on}"></button>
      <div class="grow"><b>${L(r.en, r.ar)}</b><small dir="ltr" style="text-align:${lang === 'ar' ? 'right' : 'left'}">${r.path}</small></div>
      ${r.size ? `<div class="meter"><i style="width:${Math.max(3, r.size / max * 100)}%"></i></div><span class="amt">${num(gb(r.size))}</span>` : ''}</div>`).join('')}</div>
    <div class="foot"><div class="grow"><strong id="total">${num(sum(on) ? gb(sum(on)) : on.length)}</strong> <span style="color:var(--tx2)">${L('selected', 'محددة')}</span></div><button class="btn solid" id="go" data-act="clean" ${on.length ? '' : 'disabled'}>${L('Move to Trash', 'انقل إلى السلة')}</button></div></section>`
}
function done(k) {
  const d = S[k].done
  return `<div class="center" style="padding-top:20px"><div class="scanner in">${obj('home')}</div>
    <h1 class="in" style="--i:2">${L('Clear sky!', 'صفت السماء!')}</h1><p class="lead in" style="--i:3">${d.size ? L(`${num(gb(d.size))} cleared. ${d.n} items handled.`, `أزلنا ${num(gb(d.size))} من ${num(d.n)} عناصر.`) : L(`${d.n} tasks done.`, `أنجزنا ${num(d.n)} مهام.`)}</p>
    <div class="in" style="--i:4;display:flex;gap:12px"><button class="btn solid" data-act="reset">${L('Done', 'تم')}</button><button class="btn" data-act="tolog">${L('View history', 'اعرض السجل')}</button></div></div>`
}

/* ---------- space lens ---------- */
const TREE = [['Library', 74, 'tools'], ['Movies', 41, 'privacy'], ['Documents', 28, 'apps'], ['Pictures', 22, 'files'], ['Downloads', 14, 'cleanup'], ['Projects', 9, 'performance'], ['Music', 6, 'space'], ['.cache', 4, 'log']]
const SPOT = [[220, 130, 300], [500, 30, 220], [60, 10, 180], [520, 300, 175], [40, 340, 165], [240, 455, 130], [395, 455, 120], [330, 8, 108]]
let folder = ''
function lens() {
  const items = folder ? TREE.map(([n, s, i], x) => [['Caches', 'Containers', 'Archives', 'Exports', '2024', 'Backups', 'Old', 'Temp'][x], s * .42, i]) : TREE
  const total = items.reduce((n, x) => n + x[1], 0)
  return `${folder ? `<button class="btn back in" data-act="up">${L('‹ Home folder', 'المجلد الرئيسي ›')}</button>` : ''}
  <aside class="side panel in" style="top:${folder ? 64 : 20}px"><div class="line"><div class="grow"><b style="font-size:20px">${folder || L('Home folder', 'المجلد الرئيسي')}</b><small>${num(Math.round(total) + ' GB')}</small></div></div>
    <div class="scroll">${items.map(([n, s, i], x) => `<button class="cat" data-act="dive" data-n="${n}" data-hl="${x}">${obj(i)}<b><bdi>${n}</bdi></b><bdi dir="ltr">${s.toFixed(s < 10 ? 1 : 0)} GB</bdi></button>`).join('')}</div>
    <div class="line" style="display:block;border:0"><small>${num('274 GB')} ${L('used of', 'مستخدمة من')} ${num('494 GB')}</small><div class="meter" style="width:100%"><i style="width:55%"></i></div></div></aside>
  <div class="lens">${items.map(([n, s, i], x) => { const [px, py, d] = SPOT[x]; return `<button class="ball" style="--i:${x};left:${px}px;top:${py}px;width:${d}px;height:${d}px;--c4:${HUES[i][1]}" data-act="dive" data-n="${n}" data-ball="${x}">${obj(i)}<b><bdi>${n}</bdi></b><span dir="ltr">${s.toFixed(s < 10 ? 1 : 0)} GB</span></button>` }).join('')}</div>`
}

const TOOLS = [['cleanup', 'AI clutter', 'مخلفات الذكاء', 'cleanup'], ['apps', 'Leftovers', 'بقايا التطبيقات', 'apps'], ['files', 'Duplicates', 'الملفات المكررة', 'files'], ['privacy', 'App permissions', 'أذونات التطبيقات', 'privacy'], ['log', 'Snapshots', 'لقطات Time Machine', ''], ['home', 'Screen cleaning', 'تنظيف الشاشة', ''], ['performance', 'Updates', 'التحديثات', 'apps'], ['tools', 'Menu bar', 'شريط القوائم', '']]
const toolsView = () => `<div class="head in"><h2>${L('Jump straight to one task', 'اذهب مباشرة إلى مهمة')}</h2></div><div class="grid">${TOOLS.map(([i, en, ar, to], x) => `<button class="card in" style="--i:${x}" data-act="tool" data-to="${to}">${obj(i)}<span class="num" style="font-size:20px">${L(en, ar)}</span><span class="sub">${L('Open', 'افتح')}</span></button>`).join('')}</div>`

function draw() {
  const s = S[page]
  let h
  if (page === 'tools') h = toolsView()
  else if (page === 'log') h = historyView()
  else if (s.st === 'idle') h = idle(page)
  else if (s.st === 'scan' || s.st === 'working') h = busy(page)
  else if (s.st === 'done') h = done(page)
  else if (page === 'space') h = lens()
  else h = view === 'review' ? review(page) : result(page)
  stage.innerHTML = `<div class="view">${h}</div>`
  if (s.st === 'scan' || s.st === 'working') progress(page)
  countUp(stage)
}
function bar() {
  win.dir = lang === 'ar' ? 'rtl' : 'ltr'; win.dataset.theme = theme
  top_.innerHTML = `<div class="lights"><i></i><i></i><i></i></div><nav aria-label="${L('Sections', 'الأقسام')}"><i id="pill"></i>${NAV.map(([k]) => `<button data-nav="${k}" ${k === page ? 'aria-current="page"' : ''}>${obj(k)}<span>${navName(k)}</span></button>`).join('')}</nav>
    <div class="sw"><button data-act="lang">${L('ع', 'EN')}</button><button data-act="theme" aria-label="${L('Switch light or dark', 'بدّل الفاتح والداكن')}">${theme === 'dark' ? '☀︎' : '☾'}</button></div>`
  marks(); movePill(true)
}
function movePill(jump) {
  const p = $('#pill'), b = $(`[data-nav="${page}"]`)
  if (jump) p.style.transition = 'none'
  p.style.transform = `translateX(${b.offsetLeft}px)`
  if (jump) { p.offsetWidth; p.style.transition = '' }
  top_.querySelectorAll('[data-nav]').forEach(x => x.dataset.nav === page ? x.setAttribute('aria-current', 'page') : x.removeAttribute('aria-current'))
}
function marks() {
  top_.querySelectorAll('[data-nav]').forEach(b => {
    const s = S[b.dataset.nav]; let m = $('.ring,.badge', b)
    const want = s.st === 'scan' || s.st === 'working' ? 'ring' : s.st === 'result' && b.dataset.nav !== 'space' ? 'badge' : ''
    if (!want) return m?.remove()
    if (!m || m.className !== want) { m?.remove(); m = document.createElement('i'); m.className = want; b.append(m) }
    if (want === 'ring') m.style.setProperty('--p', s.p)
  })
}
function countUp(root) {
  if (reduced) return
  root.querySelectorAll('[data-count]').forEach(el => {
    const to = +el.dataset.count, t0 = performance.now()
    const f = t => { const k = Math.min(1, (t - t0) / 1100); el.textContent = gb(to * (1 - (1 - k) ** 3)); if (k < 1 && el.isConnected) requestAnimationFrame(f) }
    requestAnimationFrame(f)
  })
}
function progress(k) {
  const s = S[k], p = $('#pct'); if (!p) return
  p.innerHTML = num(Math.round(s.p) + '%')
  $('#tick').textContent = PATHS[Math.floor(s.p / 3) % PATHS.length]
  const steps = stage.querySelectorAll('.step'), n = Math.floor(s.p / 100 * steps.length)
  steps.forEach((e, i) => e.className = 'step ' + (i < n ? 'done' : i === n ? 'now' : ''))
}
function run(k, kind) {
  const s = S[k]; s.st = kind; s.p = 0; view = 'main'
  const id = setInterval(() => {
    s.p = Math.min(100, s.p + (kind === 'scan' ? 1.7 : 2.2))
    if (page === k) { progress(k); if (kind === 'working') suck() }
    marks()
    if (s.p < 100) return
    clearInterval(id)
    s.st = kind === 'scan' ? 'result' : 'done'
    marks()
    if (page === k) { draw(); if (kind === 'working') setTimeout(() => burst(600, 300), 250) }
  }, 60)
  draw(); marks()
}
function clean(k) {
  const keys = k === 'home' ? ['cleanup'] : [k]
  const rows = keys.flatMap(key => data[key].flatMap(g => g.rows.filter(r => r.on).map(r => ({ ...r, icon: g.icon }))))
  S[k].done = { size: sum(rows), n: rows.length }
  rows.filter(r => r.size).forEach((r, i) => log.push({ t: Date.now() - i, icon: r.icon, en: r.en, ar: r.ar, path: r.path, size: r.size, outcome: r.path === '~/.Trash' ? 'removed' : 'trash', files: [r.path] }))
  run(k, 'working')
}
function toast(msg) { $('.toast')?.remove(); const e = document.createElement('div'); e.className = 'toast'; e.textContent = msg; e.setAttribute('role', 'status'); win.append(e); setTimeout(() => e.remove(), 2200) }
function go(k) { if (k === page && view === 'main') return; page = k; view = 'main'; folder = ''; sky(); movePill(); draw() }

/* ---------- particles: only run while something is flying ---------- */
const cv = $('#fx'), cx = cv.getContext('2d'); let parts = [], raf = 0
const COL = ['#ffffff', '#ffd27a', '#9fe8ff', '#b8f5d2']
function burst(x, y, n = 110) {
  if (reduced) return
  for (let i = 0; i < n; i++) { const a = Math.random() * 6.28, v = 2 + Math.random() * 9; parts.push({ x, y, vx: Math.cos(a) * v, vy: Math.sin(a) * v - 2, g: .17, life: 1, d: .008 + Math.random() * .014, r: 2 + Math.random() * 5, c: COL[i % 4], star: i % 5 === 0 }) }
  kick()
}
function suck() {
  if (reduced) return
  for (let i = 0; i < 4; i++) { const a = Math.random() * 6.28, R = 360 + Math.random() * 220, x = 600 + Math.cos(a) * R, y = 268 + Math.sin(a) * R * .65; parts.push({ x, y, tx: 600, ty: 268, life: 1, d: .028, r: 2 + Math.random() * 4, c: COL[i % 4] }) }
  kick()
}
function kick() {
  if (raf) return
  const f = () => {
    cx.setTransform(2, 0, 0, 2, 0, 0); cx.clearRect(0, 0, 1200, 780)
    parts = parts.filter(p => (p.life -= p.d) > 0)
    for (const p of parts) {
      if (p.tx !== undefined) { p.x += (p.tx - p.x) * .075 + (p.ty - p.y) * .02; p.y += (p.ty - p.y) * .075 - (p.tx - p.x) * .02 } else { p.vx *= .97; p.vy = p.vy * .97 + p.g; p.x += p.vx; p.y += p.vy }
      cx.globalAlpha = Math.min(1, p.life * 1.6); cx.fillStyle = p.c; cx.beginPath()
      if (p.star) { const r = p.r * 2; cx.moveTo(p.x, p.y - r); cx.quadraticCurveTo(p.x, p.y, p.x + r, p.y); cx.quadraticCurveTo(p.x, p.y, p.x, p.y + r); cx.quadraticCurveTo(p.x, p.y, p.x - r, p.y); cx.quadraticCurveTo(p.x, p.y, p.x, p.y - r) } else cx.arc(p.x, p.y, p.r * p.life, 0, 6.29)
      cx.fill()
    }
    raf = parts.length ? requestAnimationFrame(f) : 0
  }
  raf = requestAnimationFrame(f)
}

/* ---------- events ---------- */
win.addEventListener('click', e => {
  const nav = e.target.closest('[data-nav]'); if (nav) return go(nav.dataset.nav)
  const b = e.target.closest('[data-act]'); if (!b) return
  const a = b.dataset.act, g = () => data[page].find(x => x.key === group) || data[page][0]
  const redraw = () => { const top = $('.list .scroll')?.scrollTop; draw(); stage.querySelectorAll('.in').forEach(x => x.classList.remove('in')); if ($('.list .scroll')) $('.list .scroll').scrollTop = top }
  if (a === 'lang' || a === 'theme') { if (a === 'lang') lang = L('ar', 'en'); else theme = theme === 'dark' ? 'light' : 'dark'; store.set('lang', lang); store.set('theme', theme); bar(); sky(); draw() }
  else if (a === 'scan') run(page, 'scan')
  else if (a === 'clean') clean(page)
  else if (a === 'cardcheck') b.setAttribute('aria-checked', b.getAttribute('aria-checked') !== 'true')
  else if (a === 'review') { const [to, key] = b.dataset.to.split(':'); if (to !== page) { page = to; sky(); movePill() } S[to].st = 'result'; group = key || data[to][0].key; view = 'review'; marks(); draw() }
  else if (a === 'back') { view = 'main'; draw() }
  else if (a === 'group') { group = b.dataset.g; draw() }
  else if (a === 'row') { const r = g().rows[b.dataset.i]; r.on = !r.on; redraw() }
  else if (a === 'all') { const rows = g().rows, on = !rows.every(r => r.on); rows.forEach(r => r.on = on); redraw() }
  else if (a === 'reset') { S[page] = { st: 'idle', p: 0 }; data = DATA(); marks(); draw() }
  else if (a === 'tolog') { S[page] = { st: 'idle', p: 0 }; data = DATA(); marks(); go('log') }
  else if (a === 'open') b.closest('.entry').classList.toggle('open')
  else if (a === 'restore') { const x = log.find(x => x.t === +b.dataset.t); x.outcome = 'restored'; const r = b.closest('.entry').getBoundingClientRect(), w = win.getBoundingClientRect(), k = w.width / 1200; burst((r.left + r.width / 2 - w.left) / k, (r.top + r.height / 2 - w.top) / k, 40); $('.history .scroll').innerHTML = entries(); toast(L('Put back where it was', 'أُعيد إلى مكانه')) }
  else if (a === 'filter') { filter = b.dataset.f; redraw() }
  else if (a === 'export') toast(L('In the app this saves a file', 'في التطبيق يُحفظ ملف'))
  else if (a === 'dive') { folder = folder ? folder : b.dataset.n; draw() }
  else if (a === 'up') { folder = ''; draw() }
  else if (a === 'tool') b.dataset.to ? go(b.dataset.to) : toast(L('Not part of this prototype yet', 'ليست ضمن النموذج بعد'))
})
win.addEventListener('keydown', e => { if ((e.key === 'Enter' || e.key === ' ') && e.target.dataset.act === 'open') { e.preventDefault(); e.target.click() } })
win.addEventListener('input', e => { if (e.target.id === 'q') { query = e.target.value; $('.history .scroll').innerHTML = entries() } })
win.addEventListener('pointerover', e => { const c = e.target.closest('[data-hl]'); stage.querySelectorAll('.ball').forEach(x => x.classList.toggle('hl', !!c && x.dataset.ball === c.dataset.hl)) })

/* ---------- ambience ---------- */
$('#amb').innerHTML = [[80, 120], [760, 420], [420, -80]].map(([x, y], i) => `<i class="blob" style="left:${x}px;top:${y}px;animation-delay:${-i * 6}s"></i>`).join('') +
  Array.from({ length: 34 }, (_, i) => `<i class="star" style="left:${(i * 197) % 1190}px;top:${(i * 89) % 520 + 8}px;animation-delay:${-(i % 7) * .5}s"></i>`).join('') +
  `<i class="cloud" style="top:150px;animation-delay:-20s"></i><i class="cloud" style="top:330px;scale:.7;animation-delay:-55s;animation-duration:96s"></i>
  <svg class="hills" viewBox="0 0 1280 170" preserveAspectRatio="none"><path d="M0 100C200 40 380 70 560 110s420-60 720-20v80H0Z" fill="#fff" opacity=".07"/><path d="M0 140c220-60 420-10 640 0s420-70 640-30v60H0Z" fill="#fff" opacity=".09"/></svg>`
function fit() {
  const k = Math.min(innerWidth / 1200, (innerHeight - 26) / 780, 1.5)
  win.style.transform = `scale(${k})`
  Object.assign($('#fit').style, { width: 1200 * k + 'px', height: 780 * k + 'px' })
}
addEventListener('resize', fit)
document.addEventListener('visibilitychange', () => win.classList.toggle('paused', document.hidden))
fit(); bar(); sky(); draw()

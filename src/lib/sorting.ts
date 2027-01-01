// How the Organize tab suggests folders. Names only, no files are touched here.
export type Style = 'smart' | 'type' | 'month'
export type Kind = 'image' | 'doc' | 'installer' | 'video' | 'audio' | 'archive' | 'folder' | 'other'
export type Item = { id: number; name: string; folder: boolean; kind: Kind; bytes: number; added: number; stay: string | null; parent: string | null }
export type Category = 'invoices' | 'images' | 'shots' | 'documents' | 'installers' | 'media' | 'archives' | 'folders' | 'other'
/** A category, `group:<word>`, `month:2026-03` or `new:<folder name>`. */
export type Dest = { key: string; why: 'invoice' | 'shot' | 'word' | 'month' | Kind; word?: string }

export const CATEGORIES: Category[] = ['invoices', 'shots', 'images', 'documents', 'installers', 'media', 'archives', 'folders', 'other']
export const NAMES: Record<Category, [en: string, ar: string]> = {
  invoices: ['Invoices', 'الفواتير'], images: ['Images', 'الصور'], shots: ['Screenshots', 'لقطات الشاشة'], documents: ['Documents', 'المستندات'],
  installers: ['Installers', 'ملفات التثبيت'], media: ['Audio and video', 'الصوت والفيديو'], archives: ['Archives', 'الملفات المضغوطة'],
  folders: ['Folders', 'المجلدات'], other: ['Other', 'متفرقات'],
}
const MONTHS: [string, string][] = [['January', 'يناير'], ['February', 'فبراير'], ['March', 'مارس'], ['April', 'أبريل'], ['May', 'مايو'], ['June', 'يونيو'], ['July', 'يوليو'], ['August', 'أغسطس'], ['September', 'سبتمبر'], ['October', 'أكتوبر'], ['November', 'نوفمبر'], ['December', 'ديسمبر']]
const BY_KIND: Record<Kind, Category> = { image: 'images', doc: 'documents', installer: 'installers', video: 'media', audio: 'media', archive: 'archives', folder: 'folders', other: 'other' }

// Words too common in file names to say two files belong together.
const COMMON = new Set([
  'copy', 'final', 'new', 'old', 'screenshot', 'screen', 'shot', 'recording', 'img', 'image', 'dsc', 'photo', 'pic', 'video', 'vid', 'mov', 'mvi', 'pxl', 'rec', 'audio',
  'untitled', 'document', 'doc', 'file', 'the', 'and', 'for', 'with', 'from', 'draft', 'download', 'scan', 'version', 'edit', 'export', 'setup', 'installer', 'whatsapp', 'telegram',
  'January', 'February', 'march', 'april', 'june', 'july', 'august', 'september', 'october', 'november', 'december', 'jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec',
  'من', 'في', 'على', 'إلى', 'الى', 'عن', 'مع', 'نسخة', 'ملف', 'صورة', 'جديد', 'لقطة', 'الشاشة', 'مستند',
].map((w) => w.toLowerCase()))

const isInvoice = (i: Item) => !i.folder && (i.kind === 'doc' || i.kind === 'image') && /invoice|فاتورة/i.test(i.name)
const isShot = (i: Item) => (i.kind === 'image' || i.kind === 'video') && /^(screenshot|screen shot|screen recording|xnapper|cleanshot|لقطة الشاشة|تسجيل الشاشة)/i.test(i.name)

const stem = (name: string) => name.replace(/\.[^.]{1,8}$/, '')
const words = (name: string) => stem(name).split(/[^\p{L}\p{N}]+/u).filter((w) => [...w].length >= 3 && !/^\p{N}+$/u.test(w))

/** Files that share a name word, three or more of them. */
function shared(items: Item[]) {
  const files = new Map<string, number[]>()
  const shown = new Map<string, string>()
  for (const item of items) {
    for (const word of words(item.name)) {
      const key = word.toLowerCase()
      if (COMMON.has(key)) continue
      if (!shown.has(key)) shown.set(key, word)
      const list = files.get(key) ?? []
      if (!list.includes(item.id)) files.set(key, [...list, item.id])
    }
  }
  // The biggest family wins a file that could join two.
  const order = [...files].filter(([, ids]) => ids.length >= 3).sort((a, b) => b[1].length - a[1].length || b[0].length - a[0].length)
  const group = new Map<number, string>()
  for (const [key, ids] of order) {
    const free = ids.filter((id) => !group.has(id))
    if (free.length < 3) continue
    const word = shown.get(key)!
    for (const id of free) group.set(id, word[0].toUpperCase() + word.slice(1))
  }
  return group
}

export const month = (time: number) => {
  const d = new Date(time)
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}`
}

/** Where each movable item would go. */
export function suggest(items: Item[], style: Style): Map<number, Dest> {
  const movable = items.filter((i) => !i.stay)
  const out = new Map<number, Dest>()
  const rest: Item[] = []
  for (const i of movable) {
    if (style === 'month') out.set(i.id, { key: `month:${month(i.added)}`, why: 'month' })
    else if (style === 'type') out.set(i.id, { key: BY_KIND[i.kind], why: i.kind })
    else if (isInvoice(i)) out.set(i.id, { key: 'invoices', why: 'invoice' })
    else if (isShot(i)) out.set(i.id, { key: 'shots', why: 'shot' })
    else rest.push(i)
  }
  if (style === 'smart') {
    const group = shared(rest.filter((i) => !i.folder))
    for (const i of rest) {
      const word = group.get(i.id)
      out.set(i.id, word ? { key: `group:${word}`, why: 'word', word } : { key: BY_KIND[i.kind], why: i.kind })
    }
  }
  return out
}

/** The folder name for a destination, in the chosen language. */
export function folderName(key: string, lang: 'en' | 'ar', renamed: Record<string, string> = {}): string {
  if (renamed[key]) return renamed[key]
  const at = lang === 'ar' ? 1 : 0
  if (key.startsWith('group:') || key.startsWith('new:')) return key.slice(key.indexOf(':') + 1)
  if (key.startsWith('month:')) {
    const [y, m] = key.slice(6).split('-')
    return `${y}-${m} ${MONTHS[+m - 1][at]}`
  }
  return NAMES[key as Category]?.[at] ?? key
}

/** Categories in their usual order, then name groups, months newest first, and new folders. */
export function inOrder(keys: Iterable<string>): string[] {
  const rank = (k: string) => (k.startsWith('group:') ? 1 : k.startsWith('month:') ? 2 : k.startsWith('new:') ? 3 : CATEGORIES.indexOf(k as Category) < 1 ? 0 : 1.5)
  return [...new Set(keys)].sort((a, b) => rank(a) - rank(b) || (a.startsWith('month:') ? b.localeCompare(a) : CATEGORIES.indexOf(a as Category) - CATEGORIES.indexOf(b as Category)))
}

// Names the app refuses, because macOS would treat the folder as one item.
const LIBRARY = /\.(app|photoslibrary|aplibrary|musiclibrary|tvlibrary|imovielibrary|fcpbundle|logicx|bundle|framework|sparsebundle)$/i

/** A typed folder name, made safe to use. */
export function cleanName(name: string) {
  let clean = name.replace(/\0/g, '').replace(/[/:\\]/g, '-')
  for (let before = ''; before !== clean; ) {
    before = clean
    // Cut to length first, by whole characters, then tidy what is left.
    clean = [...clean.trim().replace(/^\.+/, '')].slice(0, 50).join('').trim().replace(LIBRARY, '')
  }
  return clean
}

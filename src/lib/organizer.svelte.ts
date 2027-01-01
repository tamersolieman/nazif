import { organizeClashes, organizeCounts, organizeMove, organizeOpen, organizePick, organizeScan, organizeSynced, organizeUndo, type Folder, type Move, type Moved, type Undone } from './backend'
import { windows } from './platform'
import { prefs } from './prefs.svelte'
import { cleanName, folderName, inOrder, suggest, type Item, type Style } from './sorting'

export type Which = 'downloads' | 'documents' | 'desktop' | 'picked'
export type Dropped = { folder?: Folder; error?: string }

/** The Organize tab keeps its place while other screens are open. */
class Organize {
  private checks = 0
  stage = $state<'start' | 'scanning' | 'review' | 'working' | 'done'>('start')
  folder = $state<Which>('downloads')
  /** Moves here also happen on the person's other devices. */
  synced = $state(false)
  picked = $state<Folder | null>(null)
  counts = $state<(number | null)[]>([])
  style = $state<Style>('smart')
  view = $state<'list' | 'tree'>('list')
  /** Language of the folder names; follows the interface until chosen. */
  lang = $state<'en' | 'ar' | null>(null)
  items = $state<Item[]>([])
  selected = $state('')
  off = $state<number[]>([])
  leave = $state<number[]>([])
  to = $state<Record<number, string>>({})
  renamed = $state<Record<string, string>>({})
  extra = $state<string[]>([])
  clashes = $state<Record<number, boolean>>({})
  result = $state<Moved | null>(null)
  undone = $state<Undone | null>(null)
  /** A reason word the screen translates. */
  error = $state('')

  names = $derived(this.lang ?? prefs.lang)
  suggested = $derived(suggest(this.items, this.style))
  movable = $derived(this.items.filter((i) => !i.stay))
  staying = $derived(this.items.filter((i) => i.stay))
  keys = $derived(inOrder([...this.movable.map((i) => this.keyOf(i)), ...this.extra]))
  moving = $derived(this.movable.filter((i) => !this.off.includes(i.id) && !(i.id in this.clashes && this.leave.includes(i.id))))

  keyOf(item: Item) { return this.to[item.id] ?? this.suggested.get(item.id)?.key ?? 'other' }
  name(key: string) { return folderName(key, this.names, this.renamed) }
  moves(items: Item[]): Move[] { return items.map((i) => ({ id: i.id, folder: this.name(this.keyOf(i)), leave: this.leave.includes(i.id) })) }

  async count() { this.counts = await organizeCounts().catch(() => []) }

  private clear() {
    this.selected = ''
    this.off = []
    this.leave = []
    this.clashes = {}
    this.regroup()
  }

  private regroup() {
    this.to = {}
    this.renamed = {}
    this.extra = []
    this.selected = ''
  }

  setStyle(style: Style) {
    this.style = style
    this.regroup()
  }

  async pick() {
    this.error = ''
    try {
      const chosen = await organizePick()
      if (chosen) { this.picked = chosen; this.folder = 'picked' }
    } catch (e) { this.error = String(e) }
  }

  drop({ folder, error }: Dropped) {
    if (this.stage !== 'start') return
    this.error = error ?? ''
    if (folder) { this.picked = folder; this.folder = 'picked' }
  }

  async scan() {
    if (this.stage === 'scanning' || this.stage === 'working') return
    this.error = ''
    this.stage = 'scanning'
    try {
      this.items = await organizeScan(this.folder)
      this.synced = windows && (await organizeSynced())
      this.clear()
      this.view = 'list'
      this.stage = 'review'
    } catch (e) {
      this.error = String(e)
      this.stage = 'start'
    }
  }

  async openFolder(id: number) {
    const inside = await organizeOpen(id).catch(() => [])
    this.items = [...this.items.filter((i) => i.id !== id), ...inside]
  }

  /** Looks for names already taken where things would go. */
  async check(moves: Move[]) {
    const asked = ++this.checks
    const found = await organizeClashes(moves).catch(() => [])
    // A later question has been asked since; its answer is the one that counts.
    if (asked !== this.checks) return
    this.clashes = Object.fromEntries(found.map((c) => [c.id, c.same]))
  }

  newFolder(label: (n: number) => string) {
    let n = 1
    const taken = new Set(this.keys.map((k) => this.name(k).toLowerCase()))
    while (taken.has(label(n).toLowerCase())) n++
    const key = `new:${label(n)}`
    this.extra = [...this.extra, key]
    this.selected = key
    return key
  }

  rename(key: string, value: string) {
    // Windows refuses more characters than the Mac, and a dot at the end.
    const clean = cleanName(windows ? value.replace(/[<>"|?*]/g, '-').replace(/\.+\s*$/, '') : value)
    if (clean) this.renamed = { ...this.renamed, [key]: clean }
  }

  /** Call only after the person has approved. */
  async move() {
    const moves = this.moves(this.moving)
    this.stage = 'working'
    this.undone = null
    try {
      this.result = await organizeMove(moves)
      this.stage = 'done'
    } catch {
      this.error = 'failed'
      this.stage = 'start'
    }
    this.items = []
  }

  async undo() {
    if (!this.result) return
    try { this.undone = await organizeUndo(this.result.time) } catch { this.error = 'failed' }
  }

  restart() {
    this.stage = 'start'
    this.result = this.undone = null
    this.items = []
    this.count()
  }
}

export const organize = new Organize()

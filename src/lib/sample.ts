// Made-up results for looking at the screens in a browser. Not part of the app.
import type { Found, MoveRow } from './backend'
import type { Item, Kind } from './sorting'

const entry = (id: number, name: string, kind: Kind, mb: number, month: number, stay: string | null = null, parent: string | null = null): Item =>
  ({ id, name, kind, folder: kind === 'folder', bytes: mb * 1e6, added: new Date(2026, month - 1, 5).getTime(), stay, parent })

const item = (id: number, rule: string, name: string, path: string, gb: number, selected: boolean, days = 40, group = 0, note = '', label = ''): Found => ({ id, rule, name, path, bytes: gb * 1e9, files: 12, days, selected, group, note, label })

export const sample = (area: string): Found[] =>
  ({
    junk: [item(0, 'caches', 'com.figma.Desktop', '~/Library/Caches/com.figma.Desktop', 7.4, true), item(1, 'xcode', 'Nazif-abc', '~/Library/Developer/Xcode/DerivedData/Nazif-abc', 2.1, true), item(2, 'installers', 'Figma.dmg', '~/Downloads/Figma.dmg', 1.8, false)],
    ai: [item(0, 'aiModels', 'huggingface', '~/.cache/huggingface', 5.9, false)],
    mail: [item(0, 'mail', 'attachments', '~/Library/Containers/com.apple.mail/Data/Library/Mail Downloads/A1', 1.1, true)],
    trash: [item(0, 'trash', 'old-video.mov', '~/.Trash/old-video.mov', 6.3, true)],
    downloads: [item(0, 'downloads', 'Figma-124.dmg', '~/Downloads/Figma-124.dmg', 0.21, true, 120), item(1, 'downloads', 'webinar.mp4', '~/Downloads/webinar.mp4', 1.7, false, 270)],
    large: [item(0, 'large', 'Ubuntu-24.04.iso', '~/Documents/VMs/Ubuntu-24.04.iso', 5.8, false, 300), item(1, 'large', 'conference-4k.mov', '~/Movies/conference-4k.mov', 4.1, false, 250), item(2, 'large', 'dataset.csv', '~/Documents/Data/dataset.csv', 0.82, false, 20)],
    dupes: [item(0, 'dupes', 'Brand-guide.pdf', '~/Documents/Brand/Brand-guide.pdf', 0.048, false, 40, 0, 'kept'), item(1, 'dupes', 'Brand-guide.pdf', '~/Downloads/Brand-guide.pdf', 0.048, true), item(2, 'dupes', 'Brand-guide (1).pdf', '~/Desktop/Brand-guide (1).pdf', 0.048, true), item(3, 'dupes', 'IMG_4021.MOV', '~/Movies/IMG_4021.MOV', 1.1, false, 40, 1, 'kept'), item(4, 'dupes', 'IMG_4021.MOV', '~/Downloads/IMG_4021.MOV', 1.1, true, 40, 1)],
    similar: [item(0, 'similar', 'IMG_1.jpg', '~/Pictures/IMG_1.jpg', 0.0031, false, 40, 0, 'best'), item(1, 'similar', 'IMG_2.jpg', '~/Pictures/IMG_2.jpg', 0.003, false), item(2, 'similar', 'IMG_3.jpg', '~/Pictures/IMG_3.jpg', 0.0029, false), item(3, 'similar', 'IMG_7.jpg', '~/Desktop/IMG_7.jpg', 0.004, false, 40, 1, 'best'), item(4, 'similar', 'IMG_8.jpg', '~/Desktop/IMG_8.jpg', 0.0038, false, 40, 1)],
    apps: [item(0, 'app', 'Sketch.app', '/Applications/Sketch.app', 0.18, true, 210, 0, '', 'Sketch'), item(1, 'support', 'com.bohemiancoding.sketch3', '~/Library/Application Support/com.bohemiancoding.sketch3', 1.4, true, 210, 0, '', 'Sketch'), item(2, 'caches', 'Sketch', '~/Library/Caches/Sketch', 0.31, false, 210, 0, 'name', 'Sketch'), item(3, 'app', 'Zoom.app', '/Applications/zoom.us.app', 0.31, true, 3, 1, '', 'Zoom')],
    leftovers: [item(0, 'leftovers', 'com.skype.skype', '~/Library/Containers/com.skype.skype', 0.39, false, 300, 0, '', 'com.skype.skype'), item(1, 'leftovers', 'com.example.helper', '~/Library/Caches/com.example.helper', 0.095, false, 90, 0, 'unsure', 'com.example.helper')],
  })[area] ?? []

export const lens = (action: string, index: number) => {
  const names = ['Library', 'Movies', 'Documents', 'Pictures', 'Downloads', 'Projects', 'Music', '.cache', 'Public']
  const sizes = [74, 41, 28, 22, 14, 9, 6, 4, 1]
  return { crumbs: action === 'open' ? ['you', names[index]] : ['you'], total: 199e9, disk: [494e9, 274e9] as [number, number], items: names.map((n, i) => item(i, 'folder', n, `~/${n}`, sizes[i], false, 0, 0, n === 'Documents' ? 'protected' : '')) }
}

export const system = {
  health: () => {
    const state = localStorage.getItem('healthSample')
    const day = Math.floor(Date.now() / 864e5)
    return {
      model: 'MacBook Pro', chip: 'Apple M1', macos: '27.4',
      storage: { name: 'Macintosh HD', free: state === 'act' ? 31e9 : 193e9, total: 494e9, purgeable: true, trend: (state === 'first' ? [[day, 193e9]] : [14, 18, 16, 24, 27, 30, 36, 40].map((v, i) => [day - 28 + i * 4, 234e9 - v * 1e9])) as [number, number][] },
      battery: state === 'desktop' ? null : { capacity: state === 'act' ? 78 : 91, cycles: 212 },
      memory: { pressure: state === 'act' ? 'look' as const : 'good' as const, used: 8.1e9, total: 16e9, heaviest: [['Chrome', 2.1e9], ['Figma', 1.4e9]] as [string, number][] },
      backup: state === 'first' ? { state: 'none' as const } : state === 'unread' ? { state: 'unknown' as const } : { state: 'done' as const, days: state === 'good' ? 1 : 23 },
      disk: true, uptime_days: state === 'good' ? 3 : 19,
      cleared: state === 'first' ? { since: null, cleanup: 0, apps: 0, files: 0, trash: 0 } : { since: new Date(2026, 11, 1).getTime(), cleanup: 31.2e9, apps: 11.3e9, files: 6.1e9, trash: 0 },
    }
  },
  organize: () => [
    entry(0, 'invoice-RTG-2041.pdf', 'doc', 0.3, 11), entry(1, 'invoice-March.pdf', 'doc', 0.2, 3), entry(2, 'فاتورة-الإنترنت.pdf', 'doc', 0.1, 12),
    entry(3, 'mrn-ep24-intro.wav', 'audio', 84, 10), entry(4, 'mrn-ep24-cover.png', 'image', 2.4, 10), entry(5, 'mrn-ep24-clip.mp4', 'video', 220, 10), entry(6, 'mrn-guest-notes.docx', 'doc', 0.1, 9),
    entry(7, 'Screenshot 2026-11-02 at 09.14.png', 'image', 1.8, 11), entry(8, 'Screenshot 2026-12-18 at 16.40.png', 'image', 2.2, 12),
    entry(9, 'garden-sketch.jpg', 'image', 4.1, 8), entry(10, 'IMG_4388.HEIC', 'image', 3.6, 7), entry(11, 'Nexus-guide.pdf', 'doc', 2.8, 2), entry(12, 'roadmap-2027.pptx', 'doc', 12, 12),
    entry(13, 'Figma-124.dmg', 'installer', 210, 6), entry(14, 'brand-assets.zip', 'archive', 96, 7), entry(15, 'old-trip-photos', 'folder', 820, 6),
    entry(16, 'nazif-website', 'folder', 180, 12, 'code'), entry(17, 'Family.photoslibrary', 'other', 5400, 9, 'library'), entry(18, 'q4-report-draft.docx', 'doc', 0.6, 12, 'open'), entry(19, 'Ubuntu.iso.part', 'other', 2100, 12, 'part'),
  ],
  inside: (id: number) => ['IMG_0012.JPG', 'IMG_0013.JPG', 'hotel-booking.pdf'].map((n, i) => entry(100 + id * 10 + i, n, n.endsWith('pdf') ? 'doc' : 'image', 2, 6, null, 'old-trip-photos')),
  traces: () => ({ wifi: 23, traces: [
    { id: 0, source: 'Safari', kind: 'history', bytes: 4.2e7, open: false },
    { id: 1, source: 'Safari', kind: 'cookies', bytes: 1.1e6, open: false },
    { id: 2, source: 'Google Chrome', kind: 'history', bytes: 9.5e7, open: true },
    { id: 3, source: 'recent', kind: 'items', bytes: 2.4e5, open: false },
  ] }),
  thumbnail: (id: number) => `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="220" height="150"><rect width="220" height="150" fill="${id < 3 ? '#7fbfe0' : '#cfe6f5'}"/><circle cx="160" cy="40" r="16" fill="#d99a3e"/><path d="M0 150L70 70L120 120L160 90L220 150Z" fill="#235a7d"/></svg>`)}`,
  programs: () => [{ id: 0, name: 'Photo Studio', publisher: 'Example Ltd', version: '4.2', bytes: 1.4e9 }],
  updates: () => ({ brew: true, store: 6, found: [
    { id: 0, name: 'visual-studio-code', from: '1.95', to: '1.97', by: 'brew' as const },
    { id: 1, name: 'Rectangle', from: '0.82', to: '0.85', by: 'feed' as const },
  ] }),
  startup: () => ({
    login: [{ name: 'Dropbox' }, { name: 'Raycast' }],
    background: [
      { id: 0, label: 'com.adobe.updater', folder: '~/Library/LaunchAgents', on: true, leftover: false },
      { id: 1, label: 'com.oldvpn.helper', folder: '/Library/LaunchAgents', on: false, leftover: true },
      { id: null, label: 'com.example.daemon', folder: '/Library/LaunchDaemons', on: true, leftover: false },
    ],
  }),
  permissions: () => [
    { name: 'Old Recorder', services: ['screen'], review: 'unused' as const },
    { name: 'Zoom', services: ['accessibility', 'screen'], review: '' as const },
    { name: 'Terminal', services: ['files'], review: '' as const },
  ],
  snapshots: () => ['2026-12-31-090000', '2026-12-30-210000', '2026-12-30-090000'],
}

export const history = () => {
  const hour = 36e5
  const row = (ago: number, path: string, bytes: number, mode: 'trash' | 'permanent', outcome: 'removed' | 'failed' | 'restored') =>
    ({ time: Date.now() - ago * hour, path, bytes, mode, outcome, files: [`${path}/a`, `${path}/b`], trashed: mode === 'trash' ? '~/.Trash/x' : undefined })
  return [
    row(1, '/Users/you/Library/Caches/com.example.player', 2.4e9, 'trash', 'removed'),
    row(2, '/Users/you/Downloads/setup.dmg', 640e6, 'trash', 'restored'),
    row(26, '/Applications/Sketch.app', 1.6e9, 'trash', 'removed'),
    row(27, '/Users/you/.Trash/old video.mov', 4.1e9, 'permanent', 'removed'),
    row(28, '/Users/you/Library/Logs/example', 120e6, 'trash', 'failed'),
    row(90, '/Users/you/Library/Developer/Xcode/DerivedData', 7.2e9, 'trash', 'removed'),
  ]
}

export const moves = (): MoveRow[] => [
  { time: Date.now() - 36e5 * 3, folder: { name: 'Desktop', path: '~/Desktop' }, bytes: 8.2e8, moved: 3, can_undo: true, undone: false, files: ['Screenshot 09.14.png → Screenshots/Screenshot 09.14.png', 'offer.pdf → Documents/offer.pdf', 'intro-cut.mp4 → Audio and video/intro-cut.mp4'] },
]

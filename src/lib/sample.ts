// Made-up results for looking at the screens in a browser. Not part of the app.
import type { Found } from './backend'

const item = (id: number, rule: string, name: string, path: string, gb: number, selected: boolean, days = 40): Found => ({ id, rule, name, path, bytes: gb * 1e9, files: 12, days, selected })

export const sample = (area: string): Found[] =>
  ({
    junk: [item(0, 'caches', 'com.figma.Desktop', '~/Library/Caches/com.figma.Desktop', 7.4, true), item(1, 'xcode', 'Nazif-abc', '~/Library/Developer/Xcode/DerivedData/Nazif-abc', 2.1, true), item(2, 'installers', 'Figma.dmg', '~/Downloads/Figma.dmg', 1.8, false)],
    ai: [item(0, 'aiModels', 'huggingface', '~/.cache/huggingface', 5.9, false)],
    mail: [item(0, 'mail', 'attachments', '~/Library/Containers/com.apple.mail/Data/Library/Mail Downloads/A1', 1.1, true)],
    trash: [item(0, 'trash', 'old-video.mov', '~/.Trash/old-video.mov', 6.3, true)],
    downloads: [item(0, 'downloads', 'Figma-124.dmg', '~/Downloads/Figma-124.dmg', 0.21, true, 120), item(1, 'downloads', 'webinar.mp4', '~/Downloads/webinar.mp4', 1.7, false, 270)],
  })[area] ?? []

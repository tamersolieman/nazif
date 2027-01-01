import test from 'node:test'
import assert from 'node:assert/strict'
import { cleanName, folderName, inOrder, suggest } from '../src/lib/sorting.ts'

const item = (id, name, kind, extra = {}) => ({ id, name, kind, folder: kind === 'folder', bytes: 1, added: new Date(2026, 2, 5).getTime(), stay: null, parent: null, ...extra })
const items = [
  item(1, 'invoice-March.pdf', 'doc'), item(2, 'فاتورة-الإنترنت.pdf', 'doc'),
  item(3, 'mrn-ep24-intro.wav', 'audio'), item(4, 'mrn-ep24-cover.png', 'image'), item(5, 'mrn-guest-notes.docx', 'doc'),
  item(6, 'Screenshot 2026-11-02 at 09.14.png', 'image'), item(7, 'garden.jpg', 'image'), item(8, 'report final.pdf', 'doc'),
  item(9, 'old final.zip', 'archive'), item(10, 'final.dmg', 'installer'), item(11, 'trip', 'folder'), item(12, 'site', 'folder', { stay: 'code' }),
]
const keys = (style) => Object.fromEntries([...suggest(items, style)].map(([id, d]) => [id, d.key]))

test('smart mix: invoices, screenshots, shared names, then type', () => {
  assert.deepEqual(keys('smart'), {
    1: 'invoices', 2: 'invoices', 3: 'group:Mrn', 4: 'group:Mrn', 5: 'group:Mrn', 6: 'shots', 7: 'images', 8: 'documents', 9: 'archives', 10: 'installers', 11: 'folders',
  })
})

test('by type and by month leave what stays alone', () => {
  assert.equal(keys('type')[1], 'documents')
  assert.equal(keys('type')[6], 'images')
  assert.equal(keys('month')[7], 'month:2026-03')
  assert.ok(!(12 in keys('type')))
})

test('folder names follow the language and stay safe', () => {
  assert.equal(folderName('month:2026-03', 'en'), '2026-03 March')
  assert.equal(folderName('invoices', 'ar'), 'الفواتير')
  assert.equal(folderName('group:Mrn', 'ar'), 'Mrn')
  assert.equal(folderName('images', 'en', { images: 'Photos' }), 'Photos')
  assert.equal(cleanName('../a/b:c '), '-a-b-c')
  assert.deepEqual(inOrder(['other', 'month:2025-01', 'invoices', 'group:Mrn', 'month:2026-01']), ['invoices', 'group:Mrn', 'other', 'month:2026-01', 'month:2025-01'])
})

test('a typed folder name is one the app accepts', () => {
  assert.equal(cleanName('. Photos'), 'Photos')
  assert.equal(cleanName('a'.repeat(49) + ' b'), 'a'.repeat(49))
  assert.equal(cleanName('Apps.app'), 'Apps')
  assert.equal(cleanName('Old.bundle.app'), 'Old')
  assert.equal(cleanName(' .. '), '')
})

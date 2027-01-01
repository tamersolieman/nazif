// Installs the built Windows app, opens it and drives it through WebView2's
// debugging port: both languages, both looks, one recycle and restore of a
// made-up file, and the window buttons. On the build machine it also organizes and
// undoes, finds large, duplicate and alike files, uninstalls a throwaway program,
// switches a startup item and clears made-up browser traces. It ends with the
// icon by the clock and what the background animation costs.
// Screenshots go to screenshots/. Run on Windows after `npx tauri build`.
import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { setTimeout as wait } from 'node:timers/promises'

const built = 'src-tauri/target/release/bundle/nsis'
const setup = readdirSync(built).find((f) => f.endsWith('-setup.exe'))
assert.ok(setup, 'no installer was built')
execFileSync(join(built, setup), ['/S'], { stdio: 'inherit' })

// The build machine runs the app as administrator, and WebView2 then takes this
// flag only from the machine-wide registry. Test machines only.
const port = '--remote-debugging-port=9222'
execFileSync('reg', ['add', 'HKLM\\Software\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments', '/v', 'nazif.exe', '/t', 'REG_SZ', '/d', port, '/f'], { stdio: 'inherit' })
const app = spawn(join(process.env.LOCALAPPDATA, 'Nazif', 'nazif.exe'), [], {
  env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: port },
})
let exited = false
app.on('exit', (code) => { exited = true; console.log(`nazif.exe ended with code ${code}`) })

async function until(what, check, seconds = 60) {
  for (let i = 0; i < seconds * 4; i++) {
    const value = await check().catch(() => null)
    if (value) return value
    await wait(250)
  }
  throw new Error(`timed out: ${what}`)
}

try {
  const page = await until('the window to open', async () => (await (await fetch('http://127.0.0.1:9222/json')).json()).find((p) => p.type === 'page'))
  const socket = new WebSocket(page.webSocketDebuggerUrl)
  await new Promise((ok, no) => { socket.onopen = ok; socket.onerror = no })
  const waiting = new Map()
  let turn = 0
  socket.onmessage = ({ data }) => { const m = JSON.parse(data); waiting.get(m.id)?.(m); waiting.delete(m.id) }
  const send = (method, params = {}) => new Promise((ok, no) => {
    const id = ++turn
    waiting.set(id, (m) => (m.error ? no(new Error(m.error.message)) : ok(m.result)))
    socket.send(JSON.stringify({ id, method, params }))
  })
  const run = async (expression) => {
    const out = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true })
    if (out.exceptionDetails) throw new Error(out.exceptionDetails.exception?.description ?? out.exceptionDetails.text)
    return out.result.value
  }

  mkdirSync('screenshots', { recursive: true })
  const shot = async (name) => {
    await wait(2500) // let the entrance animations finish
    const { data } = await send('Page.captureScreenshot', { format: 'png' })
    writeFileSync(join('screenshots', `${name}.png`), Buffer.from(data, 'base64'))
  }
  const shows = (text) => until(`"${text}" on screen`, () => run(`document.body.innerText.includes(${JSON.stringify(text)})`), 20)

  await shows('Nazif')
  await shot('0-welcome')
  for (const [lang, look, dir, words] of [['en', 'light', 'ltr', 'Your PC is'], ['ar', 'dark', 'rtl', 'حالة جهازك']]) {
    await run(`localStorage.setItem('lang', '${lang}'); localStorage.setItem('look', '${look}'); localStorage.setItem('onboarded', '1'); location.reload()`)
    await shows(words)
    assert.equal(await run('document.documentElement.dir'), dir)
    assert.equal(await run(`document.querySelectorAll('.win button').length`), 3)
    await shot(`home-${lang}-${look}`)
    // The health checks come from the Windows side of the app, not from the page.
    assert.ok(await run(`window.__TAURI_INTERNALS__.invoke('health_check').then((h) => h.storage.total > 0 && h.uptime_days !== null && h.memory.total > 0)`))
    for (const [tab, name] of [[1, 'cleanup'], [-1, 'settings']]) {
      await run(tab < 0 ? `document.querySelector('.switches button:nth-child(3)').click()` : `document.querySelectorAll('.tab')[${tab}].click()`)
      if (name === 'cleanup') await wait(6000)
      await shot(`${name}-${lang}-${look}`)
    }
  }

  // One real round through the installed app, on a made-up file only: list
  // Downloads, recycle that one item, and put it back from the history.
  const invoke = (command, args = {}) => run(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)}, ${JSON.stringify(args)})`)
  const made = join(process.env.USERPROFILE, 'Downloads', 'nazif-smoke.bin')
  writeFileSync(made, Buffer.alloc(4096, 1))
  const found = (await invoke('scan_area', { area: 'downloads' })).find((f) => f.name === 'nazif-smoke.bin')
  assert.ok(found, 'the made-up file was not listed')
  const [done] = await invoke('remove_items', { picks: [{ area: 'downloads', ids: [found.id] }], permanentConfirmed: false })
  assert.equal(done.removed, true)
  assert.equal(existsSync(made), false)
  const row = (await invoke('removal_log')).find((r) => r.path.endsWith('nazif-smoke.bin'))
  assert.equal(row.outcome, 'removed')
  assert.match(row.trashed, /\$Recycle\.Bin/i)
  await invoke('restore_item', { time: row.time, path: row.path })
  assert.equal(existsSync(made), true)
  // Scans only look; these must answer on a real Windows.
  for (const area of ['junk', 'ai', 'trash']) console.log(`${area}: ${(await invoke('scan_area', { area })).length} items`)
  // Emptying deletes for good, so only on the throwaway build machine.
  if (process.env.CI) {
    const again = (await invoke('scan_area', { area: 'downloads' })).find((f) => f.name === 'nazif-smoke.bin')
    await invoke('remove_items', { picks: [{ area: 'downloads', ids: [again.id] }], permanentConfirmed: false })
    assert.ok((await invoke('trash_info')).items >= 1)
    const [freed, left] = await invoke('empty_trash', { permanentConfirmed: true })
    assert.ok(freed >= 4096 && left === 0, `freed ${freed}, left ${left}`)
    assert.equal((await invoke('trash_info')).items, 0)
  }
  // The screens after a scan, and the history of what just happened.
  await run(`document.querySelectorAll('.tab')[1].click()`)
  await wait(1500)
  await run(`[...document.querySelectorAll('button')].find((b) => b.textContent.trim() === 'ابدأ الفحص').click()`)
  await wait(10000)
  await shot('cleanup-found-ar-dark')
  await run(`document.querySelectorAll('.tab')[9].click()`)
  await shot('history-ar-dark')
  assert.ok((await invoke('protected_folders')).includes('~\\Documents'))

  // Phase 2 makes, moves and removes files, so only on the throwaway build machine.
  if (process.env.CI) {
    const home = process.env.USERPROFILE
    const put = (folder, name, data) => { mkdirSync(join(home, folder), { recursive: true }); const p = join(home, folder, name); writeFileSync(p, data); return p }

    // A folder is organized and undone with nothing lost.
    const mine = ['nazif-org-a.pdf', 'nazif-org-b.png', 'nazif-org-ملف.txt'].map((n) => put('Downloads', n, n))
    const listed = await invoke('organize_scan', { folder: 'downloads' })
    const moves = listed.filter((e) => e.name.startsWith('nazif-org-')).map((e) => ({ id: e.id, folder: 'nazif-sorted', leave: false }))
    assert.equal(moves.length, 3)
    const moved = await invoke('organize_move', { moves })
    assert.equal(moved.moved, 3, JSON.stringify(moved))
    assert.ok(mine.every((p) => !existsSync(p)))
    assert.equal((await invoke('organize_history'))[0].can_undo, true)
    const undone = await invoke('organize_undo', { time: moved.time })
    assert.equal(undone.restored, 3, JSON.stringify(undone))
    assert.ok(mine.every((p, i) => readFileSync(p, 'utf8') === p.slice(p.lastIndexOf('\\') + 1)))
    assert.equal(existsSync(join(home, 'Downloads', 'nazif-sorted')), false)
    console.log('Organized three files and put them back.')

    const big = Buffer.alloc(101_000_000, 7)
    put('Videos', 'nazif-big.mp4', big)
    put('Videos', 'nazif-big (1).mp4', big)
    const large = await invoke('scan_area', { area: 'large' })
    assert.equal(large.filter((f) => f.name.startsWith('nazif-big')).length, 2, JSON.stringify(large))
    const dupes = (await invoke('scan_area', { area: 'dupes' })).filter((f) => f.name.startsWith('nazif-big'))
    assert.deepEqual(dupes.map((f) => [f.name, f.selected]), [['nazif-big.mp4', false], ['nazif-big (1).mp4', true]])

    // Two sizes of one picture, as plain bitmaps.
    const bitmap = (w, h) => {
      const out = Buffer.alloc(54 + w * h * 4)
      out.write('BM')
      for (const [at, value] of [[2, out.length], [10, 54], [14, 40], [18, w], [22, -h]]) out.writeInt32LE(value, at)
      out.writeUInt16LE(1, 26)
      out.writeUInt16LE(32, 28)
      for (let y = 0; y < h; y++) {
        for (let x = 0; x < w; x++) {
          const cell = Math.floor((x * 9) / w) * 7 + Math.floor((y * 8) / h) * 13 + 29
          const v = (cell * cell + cell) % 200
          out.fill(v, 54 + (y * w + x) * 4, 54 + (y * w + x) * 4 + 3)
        }
      }
      return out
    }
    put('Pictures', 'nazif-a.bmp', bitmap(450, 400))
    put('Pictures', 'nazif-b.bmp', bitmap(360, 320))
    const similar = (await invoke('scan_area', { area: 'similar' })).filter((f) => f.name.startsWith('nazif-'))
    assert.deepEqual(similar.map((f) => [f.name, f.note]), [['nazif-a.bmp', 'best'], ['nazif-b.bmp', '']])
    assert.match(await invoke('thumbnail', { id: similar[0].id }), /^data:image\/bmp;base64,Qk/)
    // Whatever is asked, one of the two stays.
    const done = await invoke('remove_items', { picks: [{ area: 'similar', ids: similar.map((f) => f.id) }], permanentConfirmed: false })
    assert.equal(done.filter((d) => d.removed).length, 0, JSON.stringify(done))
    const space = await invoke('lens_view', { action: 'scan', index: 0 })
    assert.ok(space.total > 200_000_000 && space.items.some((i) => i.name === 'Videos'), JSON.stringify(space.items.map((i) => i.name)))
    console.log(`Large, duplicate and alike files found; Space measured ${space.total} bytes.`)

    // Their screens, reloaded so each scans afresh.
    const press = (text) => run(`[...document.querySelectorAll('button')].find((b) => b.textContent.trim() === ${JSON.stringify(text)}).click()`)
    await run(`location.reload()`)
    await shows('حالة جهازك')
    await run(`document.querySelectorAll('.tab')[5].click()`)
    for (const [n, name] of [[1, 'large'], [2, 'dupes'], [3, 'similar']]) {
      await run(`document.querySelectorAll('.cat')[${n}].click()`)
      await wait(8000)
      await shot(`${name}-ar-dark`)
    }
    await run(`document.querySelectorAll('.tab')[6].click()`)
    await wait(1500)
    await press('اقترح')
    await wait(4000)
    await shot('organize-ar-dark')
    await run(`document.querySelectorAll('.tab')[7].click()`)
    await wait(1500)
    await press('ابدأ الفحص')
    await wait(15000)
    await shot('space-ar-dark')
  }

  // Phase 3 changes the registry and deletes for good, so only on the throwaway build machine.
  if (process.env.CI) {
    const local = process.env.LOCALAPPDATA
    const reg = (...args) => execFileSync('reg', args).toString()
    const current = 'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion'

    // A throwaway program whose uninstaller only removes its own entry.
    const entry = `${current}\\Uninstall\\SmokeThrowaway`
    reg('add', entry, '/v', 'DisplayName', '/d', 'Smoke Throwaway', '/f')
    reg('add', entry, '/v', 'UninstallString', '/d', `"${process.env.SystemRoot}\\System32\\reg.exe" delete "${entry}" /f`, '/f')
    mkdirSync(join(local, 'SmokeThrowaway'), { recursive: true })
    writeFileSync(join(local, 'SmokeThrowaway', 'data.bin'), Buffer.alloc(4096, 1))
    const program = (await invoke('programs')).find((p) => p.name === 'Smoke Throwaway')
    assert.ok(program, 'the throwaway program was not listed')
    await assert.rejects(invoke('uninstall_program', { id: program.id, permanentConfirmed: false }))
    assert.equal(await invoke('uninstall_program', { id: program.id, permanentConfirmed: true }), 'gone')
    const left = (await invoke('scan_area', { area: 'leftovers' })).find((f) => f.name === 'SmokeThrowaway')
    assert.ok(left && !left.selected, 'its folder was not offered, unticked')
    const [moved] = await invoke('remove_items', { picks: [{ area: 'leftovers', ids: [left.id] }], permanentConfirmed: false })
    assert.equal(moved.removed, true)
    console.log('Uninstalled a throwaway program and recycled what it left.')

    // A startup item is switched off and on again; its entry stays.
    reg('add', `${current}\\Run`, '/v', 'SmokeStartup', '/d', 'C:\\nowhere\\smoke.exe', '/f')
    const item = async () => (await invoke('startup_items')).background.find((b) => b.label === 'SmokeStartup')
    const approved = () => reg('query', `${current}\\Explorer\\StartupApproved\\Run`, '/v', 'SmokeStartup')
    let one = await item()
    assert.deepEqual([one.on, one.leftover], [true, true])
    await invoke('set_startup_item', { id: one.id, on: false })
    assert.match(approved(), /REG_BINARY\s+03000000/)
    one = await item()
    assert.equal(one.on, false)
    await invoke('set_startup_item', { id: one.id, on: true })
    assert.match(approved(), /REG_BINARY\s+020000000000000000000000/)
    assert.match(reg('query', `${current}\\Run`, '/v', 'SmokeStartup'), /smoke\.exe/)
    reg('delete', `${current}\\Run`, '/v', 'SmokeStartup', '/f')
    console.log('Switched a startup item off and on.')

    // Made-up traces of a browser this machine does not have. Bookmarks stay.
    const profile = join('AppData', 'Local', 'BraveSoftware', 'Brave-Browser', 'User Data', 'Default')
    const put = (name) => { const p = join(process.env.USERPROFILE, profile, name); mkdirSync(join(p, '..'), { recursive: true }); writeFileSync(p, Buffer.alloc(4096, 1)); return p }
    const history = put('History')
    const bookmarks = put('Bookmarks')
    const { traces } = await invoke('privacy_traces')
    const trace = traces.find((t) => t.source === 'Brave' && t.kind === 'history')
    assert.ok(trace && !trace.open, JSON.stringify(traces))
    await assert.rejects(invoke('clear_traces', { ids: [trace.id], permanentConfirmed: false }))
    assert.equal(await invoke('clear_traces', { ids: [trace.id], permanentConfirmed: true }), 1)
    assert.ok(!existsSync(history) && existsSync(bookmarks))
    console.log('Cleared a made-up browsing history and kept the bookmarks.')

    await invoke('app_permissions')
    assert.equal(await invoke('run_maintenance', { task: 'dns' }), 'done')
    console.log('Updates:', await invoke('check_updates').then((u) => JSON.stringify({ winget: u.brew, found: u.found.length }), (e) => `not checked: ${e}`))
    console.log('Health:', await invoke('health_check').then((h) => JSON.stringify({ model: h.model, battery: h.battery, disk: h.disk, backup: h.backup, memory: h.memory.pressure })))

    const press = (text) => run(`[...document.querySelectorAll('button')].find((b) => b.textContent.trim() === ${JSON.stringify(text)}).click()`)
    const open = async (tab) => { await run(`document.querySelectorAll('.tab')[${tab}].click()`); await wait(1500) }
    await run(`location.reload()`)
    await shows('حالة جهازك')
    await open(4)
    await press('ابدأ الفحص')
    await wait(3000)
    await shot('programs-ar-dark')
    await run(`document.querySelectorAll('.cat')[2].click()`)
    await wait(8000)
    await shot('updates-ar-dark')
    await open(3)
    await run(`document.querySelector('.orbwrap button').click()`)
    await wait(1500)
    await shot('tasks-ar-dark')
    await run(`document.querySelectorAll('.cat')[1].click()`)
    await wait(3000)
    await shot('startup-ar-dark')
    await open(2)
    await press('ابدأ الفحص')
    await wait(4000)
    await shot('permissions-ar-dark')
    await run(`document.querySelectorAll('.cat')[1].click()`)
    await wait(5000)
    await shot('traces-ar-dark')
    await open(8)
    await shot('tools-ar-dark')
    await open(0)
    await run(`document.querySelector('.orbit button').click()`)
    await until('Smart Care to finish', () => run(`document.querySelector('.bento') !== null`), 240)
    await shot('smart-ar-dark')
  }

  // A screen smaller than the layout gets it drawn smaller, never cut off.
  const size = await run('({ width: innerWidth, height: innerHeight, screen: screen.availWidth + "x" + screen.availHeight, scale: devicePixelRatio, threads: navigator.hardwareConcurrency })')
  console.log('Window:', JSON.stringify(size))
  assert.ok(size.width >= 1090 && size.height >= 710, 'the layout does not fit the window')

  // What the background costs while Nazif just sits there.
  const processor = () => Number(execFileSync('powershell', ['-NoProfile', '-Command', '(Get-Process nazif,msedgewebview2 | Measure-Object CPU -Sum).Sum']).toString().trim())
  await run(`document.querySelectorAll('.tab')[0].click()`)
  // Windows Server ships with animations off, which would measure nothing.
  console.log('Animations off in Windows:', await run(`matchMedia('(prefers-reduced-motion: reduce)').matches`))
  await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'no-preference' }] })
  await send('Page.bringToFront')
  console.log('Running animations:', await run(`document.getAnimations().filter((a) => a.playState === 'running').length`))
  for (const calm of [false, true]) {
    await run(`document.documentElement.classList.toggle('calm', ${calm})`)
    await wait(8000)
    const before = processor()
    await wait(20000)
    console.log(`Background ${calm ? 'holding still' : 'moving'}: ${(processor() - before).toFixed(1)} processor seconds in 20.`)
  }

  // With the icon by the clock on, closing only hides; opening Nazif again brings it back.
  const visible = () => run(`window.__TAURI_INTERNALS__.invoke('plugin:window|is_visible', { label: 'main' })`)
  const press = (n) => run(`document.querySelectorAll('.win button')[${n}].click()`)
  const toggle = async () => {
    await run(`document.querySelector('.switches button:nth-child(3)').click()`)
    await wait(1000)
    await run(`document.querySelector('input[role=switch]').click()`)
    await wait(3000)
  }
  await toggle()
  await shot('settings-icon-ar-dark')
  await press(2)
  await until('the window to hide', async () => !(await visible()), 10)
  await wait(2000)
  assert.equal(exited, false, 'closing quit the app')
  assert.equal(await run(`document.documentElement.classList.contains('paused')`), true)
  spawn(join(process.env.LOCALAPPDATA, 'Nazif', 'nazif.exe'), [], { stdio: 'ignore' })
  await until('opening Nazif again to show the window', visible, 20)
  assert.equal(await run(`document.documentElement.classList.contains('paused')`), false)
  console.log('Closed to the icon by the clock and came back.')
  await toggle()

  const maximized = () => run(`window.__TAURI_INTERNALS__.invoke('plugin:window|is_maximized', { label: 'main' })`)
  const first = await maximized()
  await press(1)
  await until('the window to change size', async () => (await maximized()) !== first, 10)
  await press(1)
  await until('the window to change back', async () => (await maximized()) === first, 10)
  // The window closes under the call, so no answer is expected.
  press(2).catch(() => {})
  await until('the app to close', async () => exited, 10)
  console.log('Nazif installed, opened in English and Arabic, and closed.')
} catch (error) {
  // What was running, and with which settings, to explain the failure.
  console.log(`nazif.exe still running: ${!exited}`)
  console.log(execFileSync('powershell', ['-NoProfile', '-Command', "Get-CimInstance Win32_Process -Filter \"Name='nazif.exe' or Name='msedgewebview2.exe'\" | ForEach-Object { $_.Name + ' ' + $_.CommandLine }"]).toString())
  throw error
} finally {
  if (!exited) app.kill()
}

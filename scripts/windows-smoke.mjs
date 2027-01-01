// Installs the built Windows app, opens it and drives it through WebView2's
// debugging port: both languages, both looks, one recycle and restore of a
// made-up file, and the window buttons.
// Screenshots go to screenshots/. Run on Windows after `npx tauri build`.
import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import { existsSync, mkdirSync, readdirSync, writeFileSync } from 'node:fs'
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
    assert.ok(await run(`window.__TAURI_INTERNALS__.invoke('health_check').then((h) => h.disk === null && h.storage.total > 0 && h.uptime_days !== null)`))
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

  const maximized = () => run(`window.__TAURI_INTERNALS__.invoke('plugin:window|is_maximized', { label: 'main' })`)
  const press = (n) => run(`document.querySelectorAll('.win button')[${n}].click()`)
  await press(1)
  await until('the window to maximize', maximized, 10)
  await press(1)
  await until('the window to restore', async () => !(await maximized()), 10)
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

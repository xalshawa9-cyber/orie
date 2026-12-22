// node --test rust/ui/bridge.test.mjs
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import vm from 'node:vm'

const source = readFileSync(new URL('./bridge.js', import.meta.url), 'utf8')

function load(origin = 'https://ui.orie.invalid', search = '?root=chrome') {
  const sent = []
  let receive
  const window = { chrome: { webview: { postMessage: m => sent.push(m), addEventListener: (_t, f) => { receive = f } } } }
  window.top = window
  vm.runInNewContext(source, { window, location: { origin, search }, URLSearchParams })
  return { window, sent, receive: data => receive({ data }) }
}

test('web pages get no bridge', () => {
  assert.equal(load('https://example.com').window.search, undefined)
})

test('root comes from the address', () => {
  assert.equal(load(undefined, '?root=overlay').window.search.root, 'overlay')
})

test('replies reach the call that asked', async () => {
  const { window, sent, receive } = load()
  const first = window.search.hello()
  const second = window.search.cmd({ do: 'tab.new' })
  receive({ type: 'reply', id: sent[1].id, ok: false, error: 'no' })
  receive({ type: 'reply', id: sent[0].id, ok: true, value: 7 })
  assert.equal(await first, 7)
  await assert.rejects(second, /no/)
})

test('state reaches listeners until they leave', () => {
  const { window, receive } = load()
  const got = []
  const off = window.search.onState(v => got.push(v))
  receive({ type: 'state', value: 1 })
  off()
  receive({ type: 'state', value: 2 })
  assert.deepEqual(got, [1])
})

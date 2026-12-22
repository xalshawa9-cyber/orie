// window.search for Oriel's interface, over WebView2 messaging instead of
// Electron IPC. Same shape as src/shared/ipc.ts (Bridge). The host injects
// this with AddScriptToExecuteOnDocumentCreated and serves the built
// interface from https://ui.orie.invalid/.
;(() => {
  const webview = window.chrome && window.chrome.webview
  // Web pages never get the bridge. The host checks the sender too.
  if (!webview || window.top !== window || location.origin !== 'https://ui.orie.invalid') return

  let next = 0
  const waiting = new Map()
  const listeners = { state: new Set(), overlay: new Set(), key: new Set(), reading: new Set() }

  webview.addEventListener('message', event => {
    const message = event.data
    if (message.type === 'reply') {
      const reply = waiting.get(message.id)
      if (!reply) return
      waiting.delete(message.id)
      if (message.ok) reply.resolve(message.value)
      else reply.reject(new Error(message.error))
    } else if (listeners[message.type]) {
      for (const listener of listeners[message.type]) listener(message.value)
    }
  })

  const ask = (type, command) => new Promise((resolve, reject) => {
    const id = ++next
    waiting.set(id, { resolve, reject })
    webview.postMessage({ id, type, command })
  })

  const on = type => listener => {
    listeners[type].add(listener)
    return () => { listeners[type].delete(listener) }
  }

  window.search = Object.freeze({
    root: new URLSearchParams(location.search).get('root') === 'overlay' ? 'overlay' : 'chrome',
    platform: 'win32',
    cmd: command => ask('command', command),
    hello: () => ask('hello'),
    overlayNow: () => ask('overlayNow'),
    onState: on('state'),
    onOverlay: on('overlay'),
    onKey: on('key'),
    onReading: on('reading'),
  })
})()

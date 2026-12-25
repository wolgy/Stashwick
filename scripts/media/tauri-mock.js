// Runs in the page before the app (Playwright addInitScript), in place of the Tauri window: the
// app's `invoke` goes to the IPC bridge (src-tauri/src/bridge.rs), which runs the real commands on
// a real repository. What only the app's window or the OS can answer (its config, events, dialogs,
// the clipboard, opening a browser or an editor) is answered here. window.__MEDIA__ is set before:
// { bridge: 'http://127.0.0.1:7091', config: {...}, folder: what the folder picker answers }.
;(() => {
  const { bridge, config, folder = null } = window.__MEDIA__
  const local = {
    load_config: () => config,
    save_config: () => null,
    take_launches: () => [],
    watch_repos: () => [],
    fetch_repos: () => [],
    pull_repos: () => [],
    // English whatever the machine's languages are
    system_locales: () => ['en-US'],
    open_url: () => null,
    open_in_editor: () => null,
    open_in_terminal: () => null,
    install_cli: () => null,
    'plugin:dialog|open': () => folder,
  }
  // the event, window, dialog and clipboard plugins: nothing to do without a window
  const plugin = (cmd) => (cmd === 'plugin:event|listen' ? ++listenerId : null)
  let listenerId = 0

  const callbacks = new Map()
  let callbackId = 0
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } },
    async invoke(cmd, args = {}) {
      if (cmd in local) return local[cmd](args)
      if (cmd.startsWith('plugin:')) return plugin(cmd)
      const res = await fetch(bridge, { method: 'POST', body: JSON.stringify({ cmd, args }) })
      const body = await res.json()
      if (!res.ok) throw body
      return body
    },
    transformCallback(cb, once = false) {
      const id = ++callbackId
      callbacks.set(id, (data) => {
        if (once) callbacks.delete(id)
        return cb?.(data)
      })
      return id
    },
    unregisterCallback: (id) => callbacks.delete(id),
    runCallback: (id, data) => callbacks.get(id)?.(data),
    callbacks,
    convertFileSrc: (path) => path,
  }
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} }
  window.isTauri = true
})()

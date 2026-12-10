<script lang="ts">
  import { api, type CliInfo } from '../lib/api'
  import { app, dialog, saveConfig, applyTheme, toast } from '../lib/store.svelte'
  import { copyText, parentDir, repoName } from '../lib/ui'
  import Panel from './Panel.svelte'

  let gitVersion = $state('')
  $effect(() => {
    api.gitVersion().then((v) => (gitVersion = v)).catch((e) => (gitVersion = String(e)))
  })

  // ───── command line (`stashwick .`, see cli.rs) ─────
  let cli = $state<CliInfo | null>(null)
  let installing = $state(false)
  $effect(() => {
    api.cliInfo().then((c) => (cli = c)).catch(() => {})
  })
  /** the command's name: the executable without folder and .exe (stashwick) */
  const cliName = $derived(repoName(cli?.exe ?? 'stashwick').replace(/\.exe$/i, '') || 'stashwick')
  const cliDir = $derived(cli ? parentDir(cli.exe) : '')
  const shQuote = (s: string) => `'${s.replace(/'/g, `'\\''`)}'`
  async function installCli() {
    installing = true
    try {
      const r = await api.installCli()
      const title = 'Install Command Line Tool'
      if (r.command) {
        const ok = await dialog({
          title,
          message: `No folder on your PATH can be written to without an administrator password, so the command was saved as ${r.path}. To finish, run this in a terminal:`,
          detail: r.command,
          ok: 'Copy Command',
          cancel: 'Close',
        })
        if (ok) copyText(r.command)
      } else {
        await dialog({
          title,
          message:
            `Installed ${r.path}. Run “stashwick .” in a terminal to open the repository you are in, or “stashwick path/to/repo”.` +
            (r.onPath ? '' : ` If the command is not found, add ${parentDir(r.path)} to your PATH.`),
          ok: 'OK',
          cancel: null,
        })
      }
    } catch (e) {
      toast('error', String(e))
    } finally {
      installing = false
    }
  }

  async function saveSettings() {
    await api.setGitPath(app.config.settings.gitPath)
    applyTheme()
    saveConfig()
    gitVersion = await api.gitVersion().catch((e) => String(e))
    toast('success', 'Settings saved')
  }
</script>

<Panel title="Settings" size="narrow" onclose={() => (app.settingsOpen = false)}>
  <div class="body form">
    <label>
      <span>Git executable <span class="dim">(empty = “git” from PATH)</span></span>
      <input type="text" bind:value={app.config.settings.gitPath} placeholder="git" spellcheck="false" />
      <span class="dim small">{gitVersion}</span>
    </label>
    <label>
      <span>Editor command <span class="dim">(file paths are appended)</span></span>
      <input type="text" bind:value={app.config.settings.editor} placeholder="zed" spellcheck="false" />
      <span class="dim small">e.g. <code>zed</code>, <code>code</code>, <code>subl</code>, <code>idea</code>; quote a path with spaces: <code>"C:\Program Files\…\subl.exe"</code></span>
    </label>
    <label>
      <span>Pull strategy</span>
      <select bind:value={app.config.settings.pullRebase}>
        <option value={false}>Merge</option>
        <option value={true}>Rebase</option>
      </select>
    </label>
    <label>
      <span>Log page size</span>
      <input type="text" bind:value={app.config.settings.logPageSize} />
    </label>
    <label>
      <span>Hide worktrees in these folders <span class="dim">(one per line)</span></span>
      <textarea rows="3" bind:value={app.config.settings.hiddenWorktreeDirs} placeholder="/path/to/folder&#10;folder-name" spellcheck="false"></textarea>
      <span class="dim small">Hidden from the sidebar only; the Worktrees panel still lists them. A path hides that folder and everything in it; a bare name hides any folder with that name.</span>
    </label>
    <div class="opt">
      <label class="check"><input type="checkbox" bind:checked={app.config.settings.watchFiles} /> Watch files for changes</label>
      <span class="dim small">Refresh as soon as files, branches or HEAD change on disk in any repository or worktree of the workspace. Off: check the open repository every 4 seconds while Stashwick is focused and the others every 30 seconds.</span>
    </div>
    <div class="opt">
      <span>Command line</span>
      {#if cli?.os === 'macos'}
        <div class="row"><button disabled={installing} onclick={installCli}>{installing ? 'Installing…' : 'Install Command Line Tool…'}</button></div>
        <span class="dim small">Adds a <code>stashwick</code> command: <code>stashwick .</code> in a terminal opens the repository you are in, <code>stashwick path/to/repo</code> another one. Install it again after moving Stashwick.</span>
      {:else if cli?.os === 'linux' && cli.appimage}
        <span class="dim small">To open repositories with <code>stashwick .</code> from a terminal, add this line to your shell profile (e.g. <code>~/.bashrc</code>):</span>
        <code class="selectable">alias stashwick={shQuote(cli.appimage)}</code>
      {:else if cli?.os === 'linux'}
        <span class="dim small"><code>{cliName} .</code> in a terminal opens the repository you are in, <code>{cliName} path/to/repo</code> another one.</span>
      {:else if cli}
        <span class="dim small">To open the repository you are in from PowerShell, run</span>
        <code class="selectable">& "{cli.exe}" .</code>
        <span class="dim small">or add <code class="selectable">{cliDir}</code> to your PATH and run <code>{cliName} .</code></span>
      {/if}
    </div>
    <label>
      <span>Theme</span>
      <select bind:value={app.config.settings.theme} onchange={applyTheme}>
        <option value="auto">Follow system</option>
        <option value="dark">Dark</option>
        <option value="light">Light</option>
      </select>
    </label>
    <div class="row" style="justify-content:flex-end">
      <button class="primary" onclick={() => { app.config.settings.logPageSize = Math.max(100, Number(app.config.settings.logPageSize) || 1000); saveSettings(); app.settingsOpen = false }}>Save</button>
    </div>
  </div>
</Panel>

<style>
  .form {
    padding: 12px 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .form label {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .form .opt {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .form label.check {
    flex-direction: row;
    align-items: center;
    gap: 6px;
  }
</style>

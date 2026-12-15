<script lang="ts">
  import { api, type CliInfo } from '../lib/api'
  import { app, dialog, saveConfig, applyTheme, toast, refreshAll } from '../lib/store.svelte'
  import { copyText, parentDir, repoName } from '../lib/ui'
  import Panel from './Panel.svelte'
  import { LOCALES, setLocale, t } from '../lib/i18n'
  import Rich from '../lib/i18n/Rich.svelte'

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
      const title = t('settings.installCliTitle')
      if (r.command) {
        const ok = await dialog({
          title,
          message: t('settings.installCliNeedsAdmin', { path: r.path }),
          detail: r.command,
          ok: t('settings.copyCommand'),
          cancel: t('common.close'),
        })
        if (ok) copyText(r.command)
      } else {
        await dialog({
          title,
          message: r.onPath
            ? t('settings.installCliDone', { path: r.path })
            : t('settings.installCliDoneNotOnPath', { path: r.path, dir: parentDir(r.path) }),
          ok: t('common.ok'),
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
    toast('success', t('settings.saved'))
  }
</script>

<Panel title={t('settings.title')} size="narrow" onclose={() => (app.settingsOpen = false)}>
  <div class="body form">
    <label>
      <span>{t('settings.gitExecutable')} <span class="dim">{t('settings.gitExecutableHint')}</span></span>
      <input type="text" bind:value={app.config.settings.gitPath} placeholder="git" spellcheck="false" />
      <span class="dim small">{gitVersion}</span>
    </label>
    <label>
      <span>{t('settings.editorCommand')} <span class="dim">{t('settings.editorCommandHint')}</span></span>
      <input type="text" bind:value={app.config.settings.editor} placeholder="zed" spellcheck="false" />
      <span class="dim small"><Rich k="settings.editorExamples" /></span>
    </label>
    <label>
      <span>{t('settings.pullStrategy')}</span>
      <select bind:value={app.config.settings.pullRebase}>
        <option value={false}>{t('settings.pullMerge')}</option>
        <option value={true}>{t('settings.pullRebase')}</option>
      </select>
    </label>
    <label>
      <span>{t('settings.logPageSize')}</span>
      <input type="text" bind:value={app.config.settings.logPageSize} />
    </label>
    <label>
      <span>{t('settings.hiddenWorktreeDirs')} <span class="dim">{t('settings.hiddenWorktreeDirsHint')}</span></span>
      <textarea rows="3" bind:value={app.config.settings.hiddenWorktreeDirs} placeholder="/path/to/folder&#10;folder-name" spellcheck="false"></textarea>
      <span class="dim small">{t('settings.hiddenWorktreeDirsHelp')}</span>
    </label>
    <div class="opt">
      <label class="check"><input type="checkbox" bind:checked={app.config.settings.watchFiles} /> {t('settings.watchFiles')}</label>
      <span class="dim small">{t('settings.watchFilesHelp')}</span>
    </div>
    <div class="opt">
      <span>{t('settings.commandLine')}</span>
      {#if cli?.os === 'macos'}
        <div class="row"><button disabled={installing} onclick={installCli}>{installing ? t('settings.installingCli') : t('settings.installCli')}</button></div>
        <span class="dim small"><Rich k="settings.cliMacHint" /></span>
      {:else if cli?.os === 'linux' && cli.appimage}
        <span class="dim small"><Rich k="settings.cliAppImageHint" /></span>
        <code class="selectable">alias stashwick={shQuote(cli.appimage)}</code>
      {:else if cli?.os === 'linux'}
        <span class="dim small"><Rich k="settings.cliLinuxHint" p={{ name: cliName }} /></span>
      {:else if cli}
        <span class="dim small">{t('settings.cliWindowsRun')}</span>
        <code class="selectable">& "{cli.exe}" .</code>
        <span class="dim small selectable-code"><Rich k="settings.cliWindowsAddToPath" p={{ dir: cliDir, name: cliName }} /></span>
      {/if}
    </div>
    <label>
      <span>{t('settings.language')}</span>
      <select bind:value={app.config.settings.language} onchange={() => setLocale(app.config.settings.language).then(() => refreshAll(true))}>
        <option value="auto">{t('settings.languageAuto')}</option>
        {#each LOCALES as l (l.code)}<option value={l.code}>{l.name}</option>{/each}
      </select>
    </label>
    <label>
      <span>{t('settings.theme')}</span>
      <select bind:value={app.config.settings.theme} onchange={applyTheme}>
        <option value="auto">{t('settings.themeAuto')}</option>
        <option value="dark">{t('settings.themeDark')}</option>
        <option value="light">{t('settings.themeLight')}</option>
      </select>
    </label>
    <div class="row" style="justify-content:flex-end">
      <button class="primary" onclick={() => { app.config.settings.logPageSize = Math.max(100, Number(app.config.settings.logPageSize) || 1000); saveSettings(); app.settingsOpen = false }}>{t('common.save')}</button>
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
  /* the folder in a translated hint, to copy it */
  .selectable-code :global(code) {
    user-select: text;
    -webkit-user-select: text;
    cursor: text;
  }
</style>

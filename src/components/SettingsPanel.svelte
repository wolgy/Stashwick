<script lang="ts">
  import { api, type CliInfo, type FoundEditor, type TerminalChoices } from '../lib/api'
  import {
    app,
    dialog,
    saveConfig,
    previewTheme,
    toast,
    refreshAll,
    checkGitVersion,
    gitTooOldMessage,
    type Settings,
  } from '../lib/store.svelte'
  import { gitTooOld } from '../lib/gitVersion'
  import { copyText, isMac } from '../lib/ui'
  import { parentDir, repoName } from '../lib/paths'
  import { open } from '@tauri-apps/plugin-dialog'
  import Panel from './Panel.svelte'
  import { LOCALES, setLocale, t } from '../lib/i18n'
  import Rich from '../lib/i18n/Rich.svelte'
  import { onDestroy } from 'svelte'

  // ───── the edits: a copy of the settings, written back on Save only ─────
  /** the settings this panel edits; the others (logOrder, groupByDir, ignoreWhitespace) are changed elsewhere */
  const FIELDS = [
    'gitPath',
    'editor',
    'findEditors',
    'terminal',
    'terminalCommand',
    'pullRebase',
    'autoFetch',
    'autoFetchMinutes',
    'logPageSize',
    'logLabelsFirst',
    'logCompactLabels',
    'logTagLabels',
    'treeClick',
    'hiddenWorktreeDirs',
    'watchFiles',
    'language',
    'theme',
    'syntaxColors',
  ] as const
  const draft = $state(Object.fromEntries(FIELDS.map((k) => [k, app.config.settings[k]])) as Pick<Settings, (typeof FIELDS)[number]>)
  /** what Save writes: the draft with its numbers made whole and not too small (a field is null while empty) */
  const edits = $derived({
    ...draft,
    logPageSize: Math.max(100, Math.round(Number(draft.logPageSize)) || 1000),
    autoFetchMinutes: Math.max(1, Math.round(Number(draft.autoFetchMinutes ?? 10))),
  })
  const dirty = $derived(FIELDS.some((k) => edits[k] !== app.config.settings[k]))

  // theme and language show at once (preview); closing the panel puts back the saved ones, see below
  function setTheme(theme: Settings['theme']) {
    draft.theme = theme
    previewTheme(theme)
  }
  const openedLanguage = app.config.settings.language
  async function restoreLanguage() {
    const saved = app.config.settings.language
    if (draft.language !== saved) await setLocale(saved)
    // the loaded repository data holds translated texts too: read it again once, in the language kept
    if (saved !== openedLanguage) refreshAll(true)
  }
  onDestroy(() => {
    previewTheme(null)
    restoreLanguage()
  })

  const themes = $derived([
    { name: t('settings.themeAuto'), on: draft.theme === 'auto', pick: () => setTheme('auto') },
    { name: t('settings.themeDark'), on: draft.theme === 'dark', pick: () => setTheme('dark') },
    { name: t('settings.themeLight'), on: draft.theme === 'light', pick: () => setTheme('light') },
  ])
  const pulls = $derived([
    { name: t('settings.pullMerge'), on: !draft.pullRebase, pick: () => (draft.pullRebase = false) },
    { name: t('settings.pullRebase'), on: draft.pullRebase, pick: () => (draft.pullRebase = true) },
  ])
  const treeClicks = $derived([
    { name: t('settings.treeClickJump'), on: draft.treeClick === 'jump', pick: () => (draft.treeClick = 'jump') },
    { name: t('settings.treeClickFilter'), on: draft.treeClick === 'filter', pick: () => (draft.treeClick = 'filter') },
    { name: t('settings.treeClickNone'), on: draft.treeClick === 'none', pick: () => (draft.treeClick = 'none') },
  ])

  const close = () => (app.settingsOpen = false)

  async function save() {
    const gitChanged = edits.gitPath !== app.config.settings.gitPath
    Object.assign(app.config.settings, edits)
    close()
    saveConfig()
    toast('success', t('settings.saved'))
    if (gitChanged) {
      // a mistyped path shows at once, not on the next git command
      try {
        await api.setGitPath(app.config.settings.gitPath)
        await checkGitVersion()
      } catch (e) {
        toast('error', String(e))
      }
    }
  }

  // ───── the git in use ─────
  let gitVersion = $state('')
  let gitError = $state(false)
  $effect(() => {
    api
      .gitVersion()
      .then((v) => (gitVersion = v))
      .catch((e) => {
        gitVersion = String(e)
        gitError = true
      })
  })

  // ───── the editors installed: quick picks for the editor command (see editors.rs) ─────
  let editors = $state<FoundEditor[]>([])
  /** the first few found are shown, the rest behind "+N more" (and the one in use, if it is folded) */
  const SHOWN_EDITORS = 3
  let allEditors = $state(false)
  const shownEditors = $derived(allEditors ? editors : editors.filter((e, i) => i < SHOWN_EDITORS || draft.editor.trim() === e.command))
  const foldedEditors = $derived(editors.length - shownEditors.length)
  $effect(() => {
    // off: nothing is looked at; turned on, the buttons show at once (the switch is saved with Save)
    if (!draft.findEditors) return void (editors = [])
    let stale = false
    api
      .findEditors()
      .then((e) => stale || (editors = e))
      .catch(() => {})
    return () => (stale = true)
  })

  /** pick the editor program (an app on macOS) in the system's file dialog: works where no editor is found */
  async function browseEditor() {
    const path = await open({ title: t('settings.chooseEditor'), defaultPath: isMac ? '/Applications' : undefined })
    if (typeof path === 'string') draft.editor = await api.editorCommandFor(path)
  }

  // ───── Open in Terminal's terminal (see terminals.rs) ─────
  /** the system's terminal and the others installed (and the one set, even if not); the list shows once they are here */
  let terminals = $state<TerminalChoices | null>(null)
  $effect(() => {
    api
      .terminalChoices(app.config.settings.terminal)
      .then((c) => (terminals = c))
      .catch(() => {})
  })

  // ───── command line (`stashwick .`, see cli.rs) ─────
  let cli = $state<CliInfo | null>(null)
  let installing = $state(false)
  $effect(() => {
    api
      .cliInfo()
      .then((c) => (cli = c))
      .catch(() => {})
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
</script>

{#snippet seg(label: string, options: { name: string; on: boolean; pick: () => void }[])}
  <div class="seg" role="group" aria-label={label}>
    {#each options as o (o.name)}<button aria-pressed={o.on} class:on={o.on} onclick={o.pick}>{o.name}</button>{/each}
  </div>
{/snippet}
{#snippet text(label: string, help: string)}
  <span class="text"><span class="label">{label}</span><span class="dim small">{help}</span></span>
{/snippet}

<Panel title={t('settings.title')} onclose={close} backdropCloses={!dirty}>
  <div class="body settings">
    <section>
      <h3 class="section-title">{t('settings.sectionAppearance')}</h3>
      <div class="group">
        <label class="item">
          <span class="label">{t('settings.language')}</span>
          <select bind:value={draft.language} onchange={() => setLocale(draft.language)}>
            <option value="auto">{t('settings.languageAuto')}</option>
            {#each LOCALES as l (l.code)}<option value={l.code}>{l.name}</option>{/each}
          </select>
        </label>
        <div class="item">
          <span class="label">{t('settings.theme')}</span>
          {@render seg(t('settings.theme'), themes)}
        </div>
        <label class="item">
          {@render text(t('settings.syntaxColors'), t('settings.syntaxColorsHelp'))}
          <input type="checkbox" class="switch" role="switch" bind:checked={draft.syntaxColors} />
        </label>
      </div>
    </section>

    <section>
      <h3 class="section-title">{t('settings.sectionGit')}</h3>
      <div class="group">
        <label class="item stack">
          <span class="label">{t('settings.gitExecutable')}</span>
          <input type="text" bind:value={draft.gitPath} placeholder="git" spellcheck="false" />
          <span class="dim small">{t('settings.gitExecutableHint')}</span>
          {#if gitVersion}<span class="dim small mono selectable" class:err={gitError || gitTooOld(gitVersion)}>{gitVersion}</span>{/if}
          {#if gitTooOld(gitVersion)}<span class="small err">{gitTooOldMessage(gitVersion)}</span>{/if}
        </label>
        <div class="item">
          {@render text(t('settings.pullStrategy'), t('settings.pullStrategyHelp'))}
          {@render seg(t('settings.pullStrategy'), pulls)}
        </div>
        <label class="item">
          {@render text(t('settings.autoFetch'), t('settings.autoFetchHelp'))}
          <input type="checkbox" class="switch" role="switch" bind:checked={draft.autoFetch} />
        </label>
        {#if draft.autoFetch}
          <label class="item">
            {@render text(t('settings.autoFetchMinutes'), t('settings.autoFetchMinutesHelp'))}
            <input type="number" class="num" min="1" bind:value={draft.autoFetchMinutes} />
          </label>
        {/if}
      </div>
    </section>

    <section>
      <h3 class="section-title">{t('settings.sectionEditor')}</h3>
      <div class="group">
        <div class="item stack">
          <label class="label" for="editor-command">{t('settings.editorCommand')}</label>
          <span class="row">
            <input id="editor-command" class="grow" type="text" bind:value={draft.editor} placeholder="zed" spellcheck="false" />
            <button onclick={browseEditor} title={t('settings.browseEditorTip')}>{t('common.browse')}</button>
          </span>
          <span class="dim small">{t('settings.editorCommandHint')}</span>
          <span class="dim small"><Rich k="settings.editorExamples" /></span>
          <label class="sub-switch">
            {@render text(t('settings.findEditors'), t('settings.findEditorsHelp'))}
            <input type="checkbox" class="switch" role="switch" bind:checked={draft.findEditors} />
          </label>
          {#if editors.length}
            <span class="picks">
              <span class="dim small">{t('settings.editorsFound')}</span>
              {#each shownEditors as e (e.name)}
                <button
                  class:primary={draft.editor.trim() === e.command}
                  onclick={() => (draft.editor = e.command)}
                  title={t('settings.useEditorTip', { command: e.command })}
                >
                  {e.name}
                </button>
              {/each}
              {#if foldedEditors}
                <button
                  class="flat"
                  onclick={() => (allEditors = true)}
                  title={editors
                    .filter((e) => !shownEditors.includes(e))
                    .map((e) => e.name)
                    .join(', ')}
                >
                  {t('settings.moreEditors', { count: foldedEditors })}
                </button>
              {:else if allEditors && editors.length > SHOWN_EDITORS}
                <button class="flat" onclick={() => (allEditors = false)}>{t('settings.fewerEditors')}</button>
              {/if}
            </span>
            <span class="dim small">{t('settings.editorsFoundNote')}</span>
          {/if}
        </div>
        {#if terminals}
          <div class="item stack">
            <label class="label" for="terminal">{t('settings.terminal')}</label>
            <select id="terminal" bind:value={draft.terminal}>
              <option value="">
                {terminals.defaultName ? t('settings.terminalSystem', { name: terminals.defaultName }) : t('settings.terminalSystemNone')}
              </option>
              {#each terminals.terminals as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
              <option value="custom">{t('settings.terminalCustom')}</option>
            </select>
            {#if draft.terminal === 'custom'}
              <input
                type="text"
                bind:value={draft.terminalCommand}
                placeholder="wezterm start --cwd"
                spellcheck="false"
                aria-label={t('settings.terminalCustom')}
              />
              <span class="dim small"><Rich k="settings.terminalCommandHint" p={{ dir: '{dir}' }} /></span>
            {/if}
            <span class="dim small">{t('settings.terminalHelp')}</span>
          </div>
        {/if}
        {#if cli?.os === 'macos'}
          <div class="item">
            <span class="text">
              <span class="label">{t('settings.commandLine')}</span>
              <span class="dim small"><Rich k="settings.cliMacHint" /></span>
            </span>
            <button disabled={installing} onclick={installCli}>
              {installing ? t('settings.installingCli') : t('settings.installCli')}
            </button>
          </div>
        {:else if cli}
          <div class="item stack">
            <span class="label">{t('settings.commandLine')}</span>
            {#if cli.os === 'linux' && cli.appimage}
              <span class="dim small"><Rich k="settings.cliAppImageHint" /></span>
              <code class="mono selectable">alias stashwick={shQuote(cli.appimage)}</code>
            {:else if cli.os === 'linux'}
              <span class="dim small"><Rich k="settings.cliLinuxHint" p={{ name: cliName }} /></span>
            {:else}
              <span class="dim small">{t('settings.cliWindowsRun')}</span>
              <code class="mono selectable">& "{cli.exe}" .</code>
              <span class="dim small selectable-code"><Rich k="settings.cliWindowsAddToPath" p={{ dir: cliDir, name: cliName }} /></span>
            {/if}
          </div>
        {/if}
      </div>
    </section>

    <section>
      <h3 class="section-title">{t('settings.sectionLog')}</h3>
      <div class="group">
        <label class="item">
          {@render text(t('settings.logLabelsFirst'), t('settings.logLabelsFirstHelp'))}
          <input type="checkbox" class="switch" role="switch" bind:checked={draft.logLabelsFirst} />
        </label>
        <label class="item">
          {@render text(t('settings.logCompactLabels'), t('settings.logCompactLabelsHelp'))}
          <input type="checkbox" class="switch" role="switch" bind:checked={draft.logCompactLabels} />
        </label>
        <label class="item">
          {@render text(t('settings.logTagLabels'), t('settings.logTagLabelsHelp'))}
          <input type="checkbox" class="switch" role="switch" bind:checked={draft.logTagLabels} />
        </label>
      </div>
    </section>

    <section>
      <h3 class="section-title">{t('settings.sectionRepositories')}</h3>
      <div class="group">
        <label class="item">
          {@render text(t('settings.watchFiles'), t('settings.watchFilesHelp'))}
          <input type="checkbox" class="switch" role="switch" bind:checked={draft.watchFiles} />
        </label>
        <label class="item">
          {@render text(t('settings.logPageSize'), t('settings.logPageSizeHelp'))}
          <input type="number" class="num" min="100" step="100" bind:value={draft.logPageSize} />
        </label>
        <div class="item stack">
          {@render text(t('settings.treeClick'), t('settings.treeClickHelp'))}
          {@render seg(t('settings.treeClick'), treeClicks)}
        </div>
        <label class="item stack">
          <span class="label">{t('settings.hiddenWorktreeDirs')}</span>
          <textarea rows="3" bind:value={draft.hiddenWorktreeDirs} placeholder="/path/to/folder&#10;folder-name" spellcheck="false"
          ></textarea>
          <span class="dim small">{t('settings.hiddenWorktreeDirsHint')}</span>
          <span class="dim small">{t('settings.hiddenWorktreeDirsHelp')}</span>
        </label>
      </div>
    </section>
  </div>
  <div class="foot row">
    <button onclick={close}>{t('common.cancel')}</button>
    <button class="primary" disabled={!dirty} onclick={save}>{t('common.save')}</button>
  </div>
</Panel>

<style>
  div.body.settings {
    padding: 4px 16px 16px;
  }
  .settings section + section {
    margin-top: 6px;
  }
  .settings .section-title {
    margin: 0;
    padding: 12px 2px 6px;
  }
  /* the settings of a section, one per row */
  .group {
    border: 1px solid var(--border2);
    border-radius: 6px;
  }
  .item {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 4px 20px;
    padding: 10px 12px;
  }
  .item + .item {
    border-top: 1px solid var(--border2);
  }
  /* a text field and its help below the label, full width */
  .item.stack {
    grid-template-columns: minmax(0, 1fr);
    align-items: stretch;
  }
  .text {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .label {
    font-weight: 500;
  }
  .item .small {
    line-height: 1.45;
  }
  .item.stack input,
  .item.stack select,
  .item.stack textarea {
    margin: 2px 0;
  }
  .item code {
    overflow-wrap: anywhere;
  }
  /* a switch inside a stacked item: its text left, the switch right, as a row of its own */
  .sub-switch {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 20px;
    margin-top: 6px;
  }
  .picks {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 6px;
  }
  .picks button {
    padding: 1px 8px;
    font-size: 12px;
  }
  .num {
    width: 90px;
    text-align: right;
  }
  .seg {
    display: flex;
  }
  .seg button {
    border-radius: 0;
  }
  .seg button + button {
    border-left: none;
  }
  .seg button:first-child {
    border-radius: 4px 0 0 4px;
  }
  .seg button:last-child {
    border-radius: 0 4px 4px 0;
  }
  .seg button.on {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--accent-fg);
  }
  /* a checkbox drawn as an on/off switch */
  .switch {
    appearance: none;
    -webkit-appearance: none;
    position: relative;
    width: 30px;
    height: 18px;
    margin: 0;
    border-radius: 9px;
    background: var(--border2);
    cursor: pointer;
    transition: background 0.15s;
  }
  .switch::before {
    content: '';
    position: absolute;
    top: 2px;
    left: 2px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.3);
    transition: transform 0.15s;
  }
  .switch:checked {
    background: var(--accent);
  }
  .switch:checked::before {
    transform: translateX(12px);
  }
  .switch:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .foot {
    justify-content: flex-end;
    padding: 10px 16px;
    border-top: 1px solid var(--border);
  }
  /* the folder in a translated hint, to copy it */
  .selectable-code :global(code) {
    user-select: text;
    -webkit-user-select: text;
    cursor: text;
  }
</style>

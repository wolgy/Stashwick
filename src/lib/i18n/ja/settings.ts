import type en from '../en/settings'
import type { Translation } from '../types'

export default {
  language: '言語',
  languageAuto: 'システムに従う',

  title: '設定',
  saved: '設定を保存しました',
  sectionAppearance: '外観',
  sectionGit: 'Git',
  sectionEditor: 'エディターとターミナル',
  sectionRepositories: 'リポジトリ',
  gitExecutable: 'Git 実行ファイル',
  gitExecutableHint: '空欄にすると PATH 上の “git” を使います。',
  editorCommand: 'エディターコマンド',
  editorCommandHint: 'ファイルパスはこのコマンドの末尾に追加されます。',
  editorExamples:
    '例: <code>zed</code>、<code>code</code>、<code>subl</code>、<code>idea</code>。スペースを含むパスは引用符で囲みます: <code>"C:\\Program Files\\…\\subl.exe"</code>',
  editorsFound: 'このコンピューターで見つかったもの：',
  useEditorTip: '{command} を使う',
  moreEditors: { other: 'ほか {count} 件' },
  fewerEditors: '折りたたむ',
  editorsFoundNote: 'このコンピューターのインストール済みアプリの一覧と PATH から見つけました。どこにも何も送信しません。',
  findEditors: 'インストール済みのエディターを探す',
  findEditorsHelp:
    'このコンピューターにインストールされた各エディターのボタンを表示し、エディターコマンドを入力できるようにします。オフ：Stashwick はエディターを探しません。',
  browseEditorTip: 'エディターのプログラムを選ぶ（macOS ではアプリ）',
  chooseEditor: 'エディターを選択',
  terminal: 'ターミナル',
  terminalSystem: 'システムの既定（{name}）',
  terminalSystemNone: 'システムの既定（見つかりません）',
  terminalCustom: 'カスタムコマンド',
  terminalHelp: '「ターミナルで開く」（サイドバーのリポジトリやワークツリーのメニュー）がそのフォルダーで開くターミナルアプリ。',
  terminalCommandHint:
    'フォルダーはこのコマンドの末尾、または <code>{dir}</code> の位置に入ります。例: <code>wezterm start --cwd</code>、<code>foot --working-directory={dir}</code>。macOS では <code>open -na アプリ名 --args …</code> でインストール場所に関係なくアプリが見つかります。',
  pullStrategy: 'プルの方法',
  pullMerge: 'マージ',
  pullRebase: 'リベース',
  pullStrategyHelp: 'プル時に、リモートブランチの新しいコミットを自分のコミットとどう統合するか。',
  autoFetch: '自動でフェッチ',
  autoFetchHelp:
    'Stashwick にフォーカスがある間、ワークスペースのリポジトリを定期的にフェッチし、先行・遅れのコミット数を最新に保ちます。サインインを求めることはなく、操作を始めると中断します。ターミナルでは、git push --force-with-lease だけでは、フェッチ済みでまだ見ていないコミットが保護されなくなります。git config --global push.useForceIfIncludes true で再び保護されます。',
  autoFetchMinutes: 'フェッチの間隔 (分)',
  autoFetchMinutesHelp: '1 以上。フェッチに失敗し続けるリポジトリは、再試行の間隔が長くなっていきます。',
  logPageSize: 'ログのページサイズ',
  logPageSizeHelp: 'ログが一度に読み込むコミット数 (100 以上)。',
  treeClick: 'ブランチツリーでシングルクリックしたとき',
  treeClickHelp:
    'ダブルクリックはどの設定でもブランチをチェックアウトします。右クリックメニューには「ブランチの先頭へ移動」と「ログにこれだけを表示」の両方があります。',
  treeClickJump: 'ブランチの先頭へ移動',
  treeClickFilter: 'ログを絞り込む',
  treeClickNone: '何もしない',
  hiddenWorktreeDirs: 'これらのフォルダのワークツリーを非表示',
  hiddenWorktreeDirsHint: '1 行に 1 つ。',
  hiddenWorktreeDirsHelp:
    'サイドバーでのみ非表示になり、ワークツリーパネルには表示されます。パスを指定するとそのフォルダとその中のすべてを、名前だけを指定するとその名前のフォルダをすべて非表示にします。',
  watchFiles: 'ファイルの変更を監視',
  watchFilesHelp:
    'ワークスペース内のいずれかのリポジトリやワークツリーで、ディスク上のファイル、ブランチ、HEAD が変わるとすぐに更新します。オフの場合は、Stashwick にフォーカスがある間、開いているリポジトリを 4 秒ごと、その他を 30 秒ごとに確認します。',
  sectionLog: 'ログ',
  logLabelsFirst: 'ブランチラベルをコミットメッセージの前に表示',
  logLabelsFirstHelp: 'オフの場合、ラベルはメッセージの後に表示され、メッセージの位置がそろいます。',
  logCompactLabels: '最初のラベルだけを表示',
  logCompactLabelsHelp:
    '各コミットにラベルを 1 つだけ表示します。最初のブランチまたはタグで、前に重なったタグアイコンの数がまとめた数を表します（IntelliJ IDEA と同じ）。ラベルにカーソルを合わせるとすべて表示されます。',
  logTagLabels: 'ログの行にタグ名を表示',
  logTagLabelsHelp: 'オフの場合、タグはコミットの詳細とブランチツリーにだけ表示されます。',
  theme: 'テーマ',
  themeAuto: 'システムに従う',
  themeDark: 'ダーク',
  themeLight: 'ライト',
  syntaxColors: '差分のシンタックスカラー',
  syntaxColorsHelp: '言語に応じてコードに色を付けます。オフの場合はプレーンテキストです。',

  commandLine: 'コマンドライン',
  installCli: 'コマンドラインツールをインストール…',
  installingCli: 'インストール中…',
  installCliTitle: 'コマンドラインツールをインストール',
  installCliNeedsAdmin:
    'PATH 上に管理者パスワードなしで書き込めるフォルダがないため、コマンドを {path} として保存しました。完了するには、ターミナルで次を実行してください:',
  copyCommand: 'コマンドをコピー',
  installCliDone:
    '{path} をインストールしました。ターミナルで “stashwick .” を実行すると現在のリポジトリが、“stashwick path/to/repo” で指定したリポジトリが開きます。',
  installCliDoneNotOnPath:
    '{path} をインストールしました。ターミナルで “stashwick .” を実行すると現在のリポジトリが、“stashwick path/to/repo” で指定したリポジトリが開きます。コマンドが見つからない場合は、{dir} を PATH に追加してください。',
  cliMacHint:
    '<code>stashwick</code> コマンドを追加します。ターミナルで <code>stashwick .</code> を実行すると現在のリポジトリが、<code>stashwick path/to/repo</code> で別のリポジトリが開きます。Stashwick を移動した後は再インストールしてください。',
  cliAppImageHint:
    'ターミナルから <code>stashwick .</code> でリポジトリを開くには、シェルのプロファイル (例: <code>~/.bashrc</code>) に次の行を追加してください:',
  cliLinuxHint:
    'ターミナルで <code>{name} .</code> を実行すると現在のリポジトリが、<code>{name} path/to/repo</code> で別のリポジトリが開きます。',
  cliWindowsRun: 'PowerShell から現在のリポジトリを開くには、次を実行します',
  cliWindowsAddToPath: 'または <code>{dir}</code> を PATH に追加して <code>{name} .</code> を実行します',
} satisfies Translation<typeof en>

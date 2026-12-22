import type en from '../en/settings'
import type { Translation } from '../types'

export default {
  language: '언어',
  languageAuto: '시스템 설정 따르기',

  title: '설정',
  saved: '설정을 저장했습니다',
  sectionAppearance: '모양',
  sectionGit: 'Git',
  sectionEditor: '편집기 및 터미널',
  sectionRepositories: '저장소',
  gitExecutable: 'Git 실행 파일',
  gitExecutableHint: '비워 두면 PATH의 “git”을 사용합니다.',
  editorCommand: '편집기 명령',
  editorCommandHint: '파일 경로가 이 명령 뒤에 붙습니다.',
  editorExamples:
    '예: <code>zed</code>, <code>code</code>, <code>subl</code>, <code>idea</code>. 공백이 있는 경로는 따옴표로 감싸세요: <code>"C:\\Program Files\\…\\subl.exe"</code>',
  editorsFound: '이 컴퓨터에서 찾음:',
  useEditorTip: '{command} 사용',
  moreEditors: { other: '{count}개 더 보기' },
  fewerEditors: '접기',
  editorsFoundNote: '이 컴퓨터의 설치된 앱 목록과 PATH에서 찾았습니다. 아무것도 외부로 보내지 않습니다.',
  findEditors: '설치된 편집기 찾기',
  findEditorsHelp:
    '이 컴퓨터에 설치된 편집기마다 버튼을 보여 주어 편집기 명령을 채울 수 있게 합니다. 끄면 Stashwick이 편집기를 찾지 않습니다.',
  browseEditorTip: '편집기 프로그램 선택(macOS에서는 앱)',
  chooseEditor: '편집기 선택',
  terminal: '터미널',
  terminalSystem: '시스템 기본값({name})',
  terminalSystemNone: '시스템 기본값(찾을 수 없음)',
  terminalCustom: '사용자 지정 명령',
  terminalHelp: '"터미널에서 열기"(사이드바의 저장소 또는 워크트리 메뉴)가 해당 폴더에서 여는 터미널 앱입니다.',
  terminalCommandHint:
    '폴더는 이 명령의 끝에 추가되거나 <code>{dir}</code> 위치에 들어갑니다. 예: <code>wezterm start --cwd</code>, <code>foot --working-directory={dir}</code>. macOS에서는 <code>open -na 앱이름 --args …</code>로 앱이 설치된 위치와 관계없이 찾을 수 있습니다.',
  pullStrategy: '풀 전략',
  pullMerge: '병합',
  pullRebase: '리베이스',
  pullStrategyHelp: '풀할 때 원격 브랜치의 새 커밋을 내 커밋과 합치는 방식입니다.',
  autoFetch: '자동으로 페치',
  autoFetchHelp:
    'Stashwick에 포커스가 있는 동안 워크스페이스의 저장소를 주기적으로 페치하여 앞섬/뒤처짐 커밋 수를 최신으로 유지합니다. 로그인을 요청하지 않으며, 작업을 시작하면 중단됩니다. 터미널에서는 git push --force-with-lease만으로는 페치되었지만 아직 보지 않은 커밋이 더 이상 보호되지 않습니다. git config --global push.useForceIfIncludes true를 실행하면 다시 보호됩니다.',
  autoFetchMinutes: '페치 간격(분)',
  autoFetchMinutesHelp: '최소 1분입니다. 페치가 계속 실패하는 저장소는 재시도 간격이 점점 길어집니다.',
  logPageSize: '로그 페이지 크기',
  logPageSizeHelp: '로그가 한 번에 불러오는 커밋 수입니다(최소 100).',
  treeClick: '브랜치 트리에서 한 번 클릭할 때',
  treeClickHelp:
    '더블 클릭은 어느 설정에서나 브랜치를 체크아웃합니다. 오른쪽 클릭 메뉴에는 "브랜치 헤드로 이동"과 "로그에서 이것만 보기"가 모두 있습니다.',
  treeClickJump: '브랜치 헤드로 이동',
  treeClickFilter: '로그 필터링',
  treeClickNone: '아무것도 하지 않음',
  hiddenWorktreeDirs: '다음 폴더의 워크트리 숨기기',
  hiddenWorktreeDirsHint: '한 줄에 하나씩.',
  hiddenWorktreeDirsHelp:
    '사이드바에서만 숨겨지며 워크트리 패널에는 계속 나열됩니다. 경로를 지정하면 그 폴더와 그 안의 모든 항목을 숨기고, 이름만 지정하면 그 이름의 모든 폴더를 숨깁니다.',
  watchFiles: '변경 사항 감시',
  watchFilesHelp:
    '워크스페이스의 저장소나 워크트리에서 디스크의 파일, 브랜치, HEAD가 바뀌면 즉시 새로 고칩니다. 끄면 Stashwick에 포커스가 있는 동안 열린 저장소는 4초마다, 나머지는 30초마다 확인합니다.',
  sectionLog: '로그',
  logLabelsFirst: '커밋 메시지 앞에 브랜치 레이블 표시',
  logLabelsFirstHelp: '끄면 레이블이 메시지 뒤에 표시되어 메시지가 나란히 정렬됩니다.',
  logCompactLabels: '첫 레이블만 표시',
  logCompactLabelsHelp:
    '커밋마다 레이블 하나만 표시합니다. 첫 브랜치나 태그이며, 앞에 겹쳐진 태그 아이콘 수가 묶인 개수를 나타냅니다(IntelliJ IDEA와 같음). 레이블에 마우스를 올리면 모두 볼 수 있습니다.',
  logTagLabels: '로그 행에 태그 이름 표시',
  logTagLabelsHelp: '끄면 태그는 커밋 세부 정보와 브랜치 트리에만 표시됩니다.',
  theme: '테마',
  themeAuto: '시스템 설정 따르기',
  themeDark: '어둡게',
  themeLight: '밝게',
  syntaxColors: 'diff 구문 색상',
  syntaxColorsHelp: '언어에 따라 코드에 색을 입힙니다. 끄면 일반 텍스트로 표시합니다.',

  commandLine: '명령줄',
  installCli: '명령줄 도구 설치…',
  installingCli: '설치하는 중…',
  installCliTitle: '명령줄 도구 설치',
  installCliNeedsAdmin:
    'PATH에 있는 폴더 중 관리자 암호 없이 쓸 수 있는 곳이 없어 명령을 {path}에 저장했습니다. 마무리하려면 터미널에서 다음을 실행하세요:',
  copyCommand: '명령 복사',
  installCliDone:
    '{path}을(를) 설치했습니다. 터미널에서 “stashwick .”을 실행하면 현재 있는 저장소가, “stashwick path/to/repo”를 실행하면 해당 저장소가 열립니다.',
  installCliDoneNotOnPath:
    '{path}을(를) 설치했습니다. 터미널에서 “stashwick .”을 실행하면 현재 있는 저장소가, “stashwick path/to/repo”를 실행하면 해당 저장소가 열립니다. 명령을 찾을 수 없다면 {dir}을(를) PATH에 추가하세요.',
  cliMacHint:
    '<code>stashwick</code> 명령을 추가합니다. 터미널에서 <code>stashwick .</code>은 현재 있는 저장소를, <code>stashwick path/to/repo</code>는 다른 저장소를 엽니다. Stashwick을 옮긴 뒤에는 다시 설치하세요.',
  cliAppImageHint: '터미널에서 <code>stashwick .</code>으로 저장소를 열려면 셸 프로필(예: <code>~/.bashrc</code>)에 다음 줄을 추가하세요:',
  cliLinuxHint: '터미널에서 <code>{name} .</code>은 현재 있는 저장소를, <code>{name} path/to/repo</code>는 다른 저장소를 엽니다.',
  cliWindowsRun: 'PowerShell에서 현재 있는 저장소를 열려면 다음을 실행하세요',
  cliWindowsAddToPath: '또는 <code>{dir}</code>을(를) PATH에 추가하고 <code>{name} .</code>을 실행하세요',
} satisfies Translation<typeof en>

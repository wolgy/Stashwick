import type en from '../en/settings'
import type { Translation } from '../types'

export default {
  language: 'Idioma',
  languageAuto: 'Según el sistema',

  title: 'Ajustes',
  saved: 'Ajustes guardados',
  sectionAppearance: 'Apariencia',
  sectionGit: 'Git',
  sectionEditor: 'Editor y terminal',
  sectionRepositories: 'Repositorios',
  gitExecutable: 'Ejecutable de Git',
  gitExecutableHint: 'Déjalo vacío para usar «git» del PATH.',
  editorCommand: 'Comando del editor',
  editorCommandHint: 'Las rutas de los archivos se añaden al final de este comando.',
  editorExamples:
    'p. ej. <code>zed</code>, <code>code</code>, <code>subl</code>, <code>idea</code>; pon entre comillas una ruta con espacios: <code>"C:\\Program Files\\…\\subl.exe"</code>',
  editorsFound: 'Encontrados en este equipo:',
  useEditorTip: 'Usar {command}',
  moreEditors: { one: '{count} más', other: '{count} más' },
  fewerEditors: 'Mostrar menos',
  editorsFoundNote: 'Encontrados en la lista de apps instaladas de este equipo y en el PATH; no se envía nada a ningún sitio.',
  findEditors: 'Buscar editores instalados',
  findEditorsHelp:
    'Muestra un botón por cada editor instalado en este equipo para rellenar el comando del editor. Desactivado: Stashwick no busca editores.',
  browseEditorTip: 'Elige el programa del editor (en macOS, su app)',
  chooseEditor: 'Elegir el editor',
  terminal: 'Terminal',
  terminalSystem: 'La del sistema ({name})',
  terminalSystemNone: 'La del sistema (no se encontró ninguna)',
  terminalCustom: 'Comando propio',
  terminalHelp:
    'La aplicación de terminal que «Abrir en la terminal» (en un repositorio o worktree de la barra lateral) abre en esa carpeta.',
  terminalCommandHint:
    'La carpeta se añade al final de este comando, o va donde esté <code>{dir}</code>: p. ej. <code>wezterm start --cwd</code>, <code>foot --working-directory={dir}</code>. En macOS, <code>open -na NombreApp --args …</code> encuentra la aplicación esté donde esté instalada.',
  pullStrategy: 'Estrategia de pull',
  pullMerge: 'Merge',
  pullRebase: 'Rebase',
  pullStrategyHelp: 'Cómo combina Traer los commits nuevos de la rama remota con los tuyos.',
  autoFetch: 'Fetch automático',
  autoFetchHelp:
    'Hacer fetch periódicamente de los repositorios del espacio de trabajo mientras Stashwick tiene el foco, para que los contadores de commits por delante y por detrás estén al día. Nunca te pide iniciar sesión y se detiene cuando empiezas una operación. En un terminal, git push --force-with-lease por sí solo deja de proteger los commits ya obtenidos que aún no has visto; git config --global push.useForceIfIncludes true recupera esa protección.',
  autoFetchMinutes: 'Minutos entre cada fetch',
  autoFetchMinutesHelp: 'Como mínimo 1. Un repositorio cuyo fetch sigue fallando se reintenta cada vez con menos frecuencia.',
  logPageSize: 'Tamaño de página del Log',
  logPageSizeHelp: 'Cuántos commits carga el Log de una vez; como mínimo 100.',
  treeClick: 'Al hacer un solo clic en el árbol de ramas',
  treeClickHelp:
    'El doble clic siempre hace checkout de la rama; el menú contextual tiene tanto Ir a la punta de la rama como Mostrar solo en el Log.',
  treeClickJump: 'Ir a la punta de la rama',
  treeClickFilter: 'Filtrar el Log',
  treeClickNone: 'No hacer nada',
  hiddenWorktreeDirs: 'Ocultar árboles de trabajo en estas carpetas',
  hiddenWorktreeDirsHint: 'Una por línea.',
  hiddenWorktreeDirsHelp:
    'Solo se ocultan de la barra lateral; el panel de Árboles de trabajo los sigue listando. Una ruta oculta esa carpeta y todo lo que contiene; un nombre suelto oculta cualquier carpeta con ese nombre.',
  watchFiles: 'Vigilar cambios en los archivos',
  watchFilesHelp:
    'Actualizar en cuanto cambien en disco los archivos, las ramas o HEAD de cualquier repositorio o árbol de trabajo del espacio de trabajo. Desactivado: comprobar el repositorio abierto cada 4 segundos mientras Stashwick tiene el foco y los demás cada 30 segundos.',
  sectionLog: 'Registro',
  logLabelsFirst: 'Mostrar las etiquetas de rama antes del mensaje del commit',
  logLabelsFirstHelp: 'Desactivado: las etiquetas van después del mensaje, así los mensajes quedan alineados.',
  logCompactLabels: 'Mostrar solo la primera etiqueta',
  logCompactLabelsHelp:
    'Cada commit tiene una etiqueta: la primera rama o etiqueta; los iconos de etiqueta apilados delante indican cuántas agrupa (como IntelliJ IDEA). Pasa el puntero sobre la etiqueta para verlas todas.',
  logTagLabels: 'Mostrar los nombres de las etiquetas en las filas del registro',
  logTagLabelsHelp: 'Desactivado: las etiquetas solo aparecen en los detalles del commit y en el árbol de ramas.',
  theme: 'Tema',
  themeAuto: 'Según el sistema',
  themeDark: 'Oscuro',
  themeLight: 'Claro',
  syntaxColors: 'Colores de sintaxis en los diffs',
  syntaxColorsHelp: 'Colorea el código según su lenguaje. Desactivado: texto sin formato.',

  commandLine: 'Línea de comandos',
  installCli: 'Instalar herramienta de línea de comandos…',
  installingCli: 'Instalando…',
  installCliTitle: 'Instalar herramienta de línea de comandos',
  installCliNeedsAdmin:
    'No se puede escribir en ninguna carpeta de tu PATH sin contraseña de administrador, así que el comando se guardó como {path}. Para terminar, ejecuta esto en una terminal:',
  copyCommand: 'Copiar comando',
  installCliDone:
    'Se instaló {path}. Ejecuta «stashwick .» en una terminal para abrir el repositorio en el que estás, o «stashwick path/to/repo».',
  installCliDoneNotOnPath:
    'Se instaló {path}. Ejecuta «stashwick .» en una terminal para abrir el repositorio en el que estás, o «stashwick path/to/repo». Si no se encuentra el comando, añade {dir} a tu PATH.',
  cliMacHint:
    'Añade un comando <code>stashwick</code>: <code>stashwick .</code> en una terminal abre el repositorio en el que estás, <code>stashwick path/to/repo</code> otro. Vuelve a instalarlo después de mover Stashwick.',
  cliAppImageHint:
    'Para abrir repositorios con <code>stashwick .</code> desde una terminal, añade esta línea al perfil de tu shell (p. ej. <code>~/.bashrc</code>):',
  cliLinuxHint: '<code>{name} .</code> en una terminal abre el repositorio en el que estás, <code>{name} path/to/repo</code> otro.',
  cliWindowsRun: 'Para abrir desde PowerShell el repositorio en el que estás, ejecuta',
  cliWindowsAddToPath: 'o añade <code>{dir}</code> a tu PATH y ejecuta <code>{name} .</code>',
} satisfies Translation<typeof en>

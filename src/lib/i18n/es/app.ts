import type en from '../en/app'
import type { Translation } from '../types'

export default {
  welcome: 'Para empezar, añade, clona o inicializa un repositorio con los botones de la izquierda.',
  welcomeWorkspaces:
    'Los espacios de trabajo agrupan repositorios relacionados; cambia de uno a otro con el selector de arriba a la izquierda.',
  shortcutsHint:
    '{mod}K commit · {mod}Shift+K push · {mod}T pull · {mod}Shift+F / {mod}Shift+T obtener / traer todo · {mod}B ramas · {mod}L log · {mod}F buscar en el log · {mod}1–9 cambiar de repo · F5 actualizar',

  worktreesTitle: 'Árboles de trabajo: listar, añadir, abrir y eliminar',
  branchesTitle: 'Ramas ({shortcut})',
  showSidebar: 'Mostrar la barra lateral ({shortcut})',
  commitTab: 'Commit',
  logTab: 'Log',
  annotateTab: 'Anotar: {name}',
  annotateTabTitle: 'Anotar {path}',
  compareTab: 'Comparar: {a} ↔ {b}',
  compareTabTitle: 'Comparar {a} ↔ {b}',
  overviewTab: 'Resumen',
  overviewTabTitle: 'Resumen del espacio de trabajo: todos los repositorios y árboles de trabajo',
  review: 'Revisar',
  reviewTitle:
    'Revisar cambios: este checkout frente a su rama base desde la base de merge, incluidos los archivos sin commit y sin seguimiento',
  finish: 'Finalizar…',
  finishTitle:
    'Finalizar árbol de trabajo: hacer merge, squash o rebase de la rama de este árbol de trabajo en la rama base, luego eliminar el árbol de trabajo y borrar la rama',
  finishBranchTitle:
    'Finalizar rama: hacer merge, squash o rebase de esta rama en la rama base, luego cambiar a la rama base y borrar esta',
  fetch: 'Obtener',
  fetchTitle: 'Obtener de todos los remotos',
  pull: 'Traer',
  pullTitle: 'Traer ({shortcut}): clic derecho para ver opciones',
  pullOptions: 'Traer con opciones…',
  push: 'Push',
  pushTitle: 'Push ({shortcut})',
  stash: 'Stash',
  stashTitle: 'Guardar los cambios en stash',
  stashes: 'Stashes…',
  stashesTitle: 'Lista de stashes',
  refreshTitle: 'Actualizar (F5)',
  settings: 'Ajustes',

  mergeInProgress: 'Merge en curso',
  rebaseInProgress: 'Rebase en curso',
  cherryPickInProgress: 'Cherry-pick en curso',
  revertInProgress: 'Revert en curso',
  conflictedFiles: {
    one: '{count} archivo con conflictos',
    many: '{count} archivos con conflictos',
    other: '{count} archivos con conflictos',
  },
  resolveConflicts: 'Resolver conflictos…',

  ready: 'Listo',
  cancelOpTitle: 'Detener {title}',
  tracking: 'siguiendo a {upstream}',
  trackingGone: 'siguiendo a {upstream} (eliminado)',
  console: 'Consola',
} satisfies Translation<typeof en>

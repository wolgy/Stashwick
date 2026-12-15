import type en from '../en/overview'
import type { Translation } from '../types'

export default {
  conflictedFiles: {
    one: '{count} archivo con conflictos',
    many: '{count} archivos con conflictos',
    other: '{count} archivos con conflictos',
  },
  mergeInProgress: 'merge en curso',
  rebaseInProgress: 'rebase en curso',
  cherryPickInProgress: 'cherry-pick en curso',
  revertInProgress: 'revert en curso',
  lastFetchFailed: 'el último fetch / pull falló: {error}',
  divergedFrom: 'divergió de {upstream} (↑{ahead} ↓{behind})',
  divergedFromUpstream: 'divergió del upstream (↑{ahead} ↓{behind})',
  behindBranch: '{count} por detrás de {upstream}',
  behindUpstream: '{count} por detrás del upstream',
  uncommittedChanges: {
    one: '{count} cambio sin commit',
    many: '{count} cambios sin commit',
    other: '{count} cambios sin commit',
  },

  fetch: 'Obtener',
  pullFastForward: 'Traer (solo fast-forward)',
  compareWith: 'Comparar con {base}',
  compareWithBase: 'Comparar con la base',

  repositories: { one: '{count} repositorio', many: '{count} repositorios', other: '{count} repositorios' },
  worktrees: { one: '{count} árbol de trabajo', many: '{count} árboles de trabajo', other: '{count} árboles de trabajo' },
  needAttention: {
    one: '{count} requiere atención',
    many: '{count} requieren atención',
    other: '{count} requieren atención',
  },
  fetchAll: 'Obtener todo',
  fetchAllTitle: 'git fetch --all --prune en cada repositorio',
  pullAll: 'Traer todo',
  pullAllTitle: 'Hacer fetch y luego fast-forward de cada repositorio y árbol de trabajo donde sea seguro',

  needsAttentionFirst: 'Primero lo que requiere atención',
  colName: 'Nombre',
  colBranch: 'Rama',
  colChanges: 'Cambios',
  aheadBehindTitle: 'Por delante / por detrás del upstream',
  colState: 'Estado',
  colLastCommit: 'Último commit',
  colLastFetch: 'Último fetch / pull',

  linkedWorktreeOf: 'Árbol de trabajo vinculado de {repo}',
  noUpstream: 'sin upstream',
  conflicts: 'Conflictos',
  changedFiles: 'Archivos modificados',
  aheadToPush: 'Por delante (para push)',
  behindToPull: 'Por detrás (para pull)',
  noteFailed: 'falló: {message}',
  noteSkipped: 'omitido: {message}',
  openTitle: 'Abrir (doble clic en la fila)',
  fetchTitle: 'Obtener de todos los remotos',
  pull: 'Traer',
  pullTitle: 'Hacer fetch y luego fast-forward si es seguro',
  compare: 'Comparar',
  compareTitle: 'Comparar {branch} con {base} (cambios desde la base de merge)',
  noBaseTitle: 'No hay rama main/master con la que comparar',
  review: 'Revisar',
  reviewTitle:
    'Revisar cambios: todo desde que se bifurcó de {base}, incluidos los archivos sin commit y sin seguimiento, con marcas de Visto',
  reviewTitleNoBase:
    'Revisar cambios: todo desde que se bifurcó de la rama base, incluidos los archivos sin commit y sin seguimiento, con marcas de Visto',
  editor: 'Editor',
  openInEditor: 'Abrir en el editor',
  finish: 'Finalizar…',
  finishTitle:
    'Finalizar árbol de trabajo: hacer merge, squash o rebase de su rama en la rama base, luego eliminar el árbol de trabajo y borrar la rama',
  noRepos: 'Aún no hay repositorios en este espacio de trabajo.',
} satisfies Translation<typeof en>

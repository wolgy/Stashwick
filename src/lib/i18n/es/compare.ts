import type en from '../en/compare'
import type { Translation } from '../types'

export default {
  sameCommit: '{a} y {b} apuntan al mismo commit ({hash}): no hay nada que comparar.',
  alreadyContained:
    '{b} ya está contenido en {a}, así que no añade nada desde la base de merge. Cambia a Diff directo para ver en qué se diferencian.',
  ownBaseRemote:
    '{branch} es la propia rama base: esto muestra lo que tiene y {remote} no (commits sin push) y sus cambios sin commit.',
  ownBaseLocal: '{branch} es la propia rama base: esto muestra solo sus cambios sin commit.',

  changedFiles: 'Archivos modificados',
  changesSinceMergeBase: 'Cambios desde la base de merge {hash}',
  changedFilesDirect: 'Archivos modificados (diff directo)',

  showInLog: 'Mostrar en el Log',
  copyRevisionNumber: 'Copiar número de revisión',
  copySubject: 'Copiar asunto',

  allViewed: 'Todos los archivos están vistos',
  noUnviewedAfter: 'No hay ningún archivo sin ver después de este',
  noUnviewedBefore: 'No hay ningún archivo sin ver antes de este',

  showDiff: 'Mostrar diff',
  annotateAt: 'Anotar en {rev}',
  annotate: 'Anotar',
  showHistory: 'Mostrar historial',
  copyPath: 'Copiar ruta',

  workingTreeOnlyB: 'El árbol de trabajo solo puede ser B',
  swap: 'Intercambiar A y B',
  mergeBaseMode: 'Cambios desde la base de merge',
  mergeBaseModeTitle: 'Lo que B añade desde que se bifurcó de A (git diff A...B): para revisar una rama',
  directMode: 'Diff directo',
  directModeTitle: 'Todo lo que difiere entre A y B (git diff A B)',
  comparing: 'Comparando…',
  mergeBase: 'base de merge',
  mergeBaseTitle: 'Base de merge (ancestro común) de A y B: {hash}',
  review: 'Revisar',
  reviewTitle:
    'Revisar cambios: la rama base (A) frente al árbol de trabajo de este checkout (B), desde la base de merge',

  commitsOnlyIn: 'En {inRef}, no en {notRef}',
  commitsOnlyInTitle: 'Commits de {inRef} que no están en {notRef}',
  noCommits: 'No hay commits',
  clickToShowInLog: 'Clic para mostrar en el Log',
  onlyNewest: {
    one: 'Solo se lista el commit más reciente.',
    many: 'Solo se listan los {n} commits más recientes.',
    other: 'Solo se listan los {n} commits más recientes.',
  },
  sameCommitEmpty: 'Mismo commit',
  noDifferences: 'Sin diferencias',
} satisfies Translation<typeof en>

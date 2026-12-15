import type en from '../en/annotate'
import type { Translation } from '../types'

export default {
  notCommittedYet: 'Sin commit todavía',
  notCommittedYetTip: 'Sin commit todavía (árbol de trabajo)',
  asPath: 'como {path}',
  clickForDetails: 'Clic para ver detalles · doble clic para mostrar en el Log',
  showInLog: 'Mostrar en el Log',
  annotatePrevious: 'Anotar revisión anterior',
  copyRevision: 'Copiar número de revisión',
  copySubject: 'Copiar asunto',
  backTip: 'Volver a la revisión más reciente',
  back: 'Atrás',
  atRev: 'en {rev}',
  workingTree: 'árbol de trabajo',
  lineCount: { one: '{n} línea', many: '{n} líneas', other: '{n} líneas' },
  commitCount: { one: '{n} commit', many: '{n} commits', other: '{n} commits' },
  firstAnnotated: { one: 'primera línea anotada', many: 'primeras {n} anotadas', other: 'primeras {n} anotadas' },
  annotating: 'Anotando…',
  openInEditor: 'Abrir en el editor',
  emptyFile: 'Archivo vacío',
  workingTreeChanges: '— cambios en el árbol de trabajo',
  annotatePreviousTip: 'Anotar {path} en {rev}',
  noEarlierRevision: 'No hay revisión anterior',
  copyHash: 'Copiar hash',
  hideDetails: 'Ocultar detalles',
} satisfies Translation<typeof en>

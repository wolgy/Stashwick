import type en from '../en/panels'
import type { Translation } from '../types'

export default {
  more: 'Más',

  remotesTitle: 'Remotos',
  addRemote: 'Añadir remoto…',
  changeUrl: 'Cambiar URL…',
  renameRemote: 'Renombrar…',
  copyUrl: 'Copiar URL',
  removeRemote: 'Eliminar…',
  noUrl: 'sin URL',
  editRemote: 'Editar…',
  editRemoteTooltip: 'Cambiar la URL de fetch / push',
  noRemotes: 'No hay remotos. Añade uno para hacer push y pull.',
  remotesHint:
    'Doble clic para cambiar la URL, clic derecho para renombrar o eliminar. Eliminar un remoto nunca cambia nada en el servidor.',

  stashesTitle: 'Stashes',
  stashChanges: 'Guardar cambios en stash…',
  stashPop: 'Pop',
  stashPopTooltip: 'Aplicar y eliminar',
  stashApplyTooltip: 'Aplicar y conservar el stash',
  stashDeleteTooltip: 'Eliminar',
  noStashes: 'No hay stashes',
  dropStashTitle: 'Descartar stash',
  dropStashConfirm: '¿Eliminar {ref} «{message}»? No se puede deshacer.',
  dropStashOk: 'Descartar',
  stashPopOp: 'Stash pop {ref}',
  stashApplyOp: 'Stash apply {ref}',
  stashDropOp: 'Stash drop {ref}',

  worktreesTitle: 'Árboles de trabajo',
  pruneStale: 'Purgar obsoletos',
  pruneStaleTooltip: 'Olvidar los árboles de trabajo cuya carpeta se eliminó',
  newWorktree: 'Nuevo árbol de trabajo…',
  openInStashwick: 'Abrir en Stashwick',
  unlockWorktree: 'Desbloquear',
  lockWorktree: 'Bloquear…',
  moveWorktree: 'Mover…',
  removeWorktree: 'Eliminar…',
  tagMain: 'principal',
  tagCurrent: 'actual',
  tagLocked: 'bloqueado',
  tagMissing: 'ausente',
  bare: '(bare)',
  detachedAt: 'desacoplado en {hash}',
  openWorktreeTooltip: 'Cambiar Stashwick a este árbol de trabajo',
  openInEditorTooltip: 'Abrir en el editor',
  worktreesHint:
    'Una rama solo puede tener checkout en un árbol de trabajo a la vez. Doble clic para abrir, clic derecho para más opciones.',

  consoleTitle: 'Consola',
  clearConsole: 'Limpiar',
  noOperations: 'Aún no hay operaciones.',
} satisfies Translation<typeof en>

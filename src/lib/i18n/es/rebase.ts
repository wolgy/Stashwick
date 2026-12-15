import type en from '../en/rebase'
import type { Translation } from '../types'

export default {
  hintPick: 'Conservar el commit',
  hintReword: 'Conservar el commit y cambiar su mensaje',
  hintEdit: 'Detenerse tras este commit para modificarlo con amend y luego Continuar',
  hintSquash: 'Combinar con el commit de arriba y editar el mensaje combinado',
  hintFixup: 'Combinar con el commit de arriba y descartar el mensaje de este commit',
  hintDrop: 'Quitar el commit',
  // {action} is the git verb (squash/fixup), kept in English, so the sentence names the action instead of conjugating it.
  cantCombine: 'No se puede aplicar {action} a {hash}: no hay ningún commit conservado encima con el que combinarlo.',
  allDropped: 'Se han descartado todos los commits. Conserva al menos uno.',
  emptyMessage: 'El mensaje de {hash} está vacío.',
  title: 'Rebase interactivo desde {from}',
  help: 'Del más antiguo al más reciente: los commits se aplican de arriba abajo. Squash y fixup combinan un commit con el commit conservado que tiene encima. Arrastra o usa Alt+↑/↓ para reordenar; P R E S F D asignan la acción.',
  dragToReorder: 'Arrastra para reordenar',
  squashedInto: 'Combinado (squash) en {hash} {subject}',
  fixedUpInto: 'Combinado (fixup) en {hash} {subject}',
  intoHash: 'en {hash}',
  nothingToCombineInto: 'nada con lo que combinar',
  alreadyPushedTo: 'Ya enviado con push a {upstream}',
  pushed: 'con push',
  rewordInCombined: 'El nuevo mensaje se define en el mensaje combinado de abajo.',
  newCommitMessage: 'Nuevo mensaje del commit',
  combinedFor: {
    one: 'Mensaje combinado para <code>{hash}</code> + {count} commit ({hashes})',
    many: 'Mensaje combinado para <code>{hash}</code> + {count} commits ({hashes})',
    other: 'Mensaje combinado para <code>{hash}</code> + {count} commits ({hashes})',
  },
  rebuildMessage: 'Reconstruirlo a partir de los mensajes de los commits',
  reset: 'Restablecer',
  allPushed: 'Estos commits ya se enviaron con push a {upstream}. Después del rebase tendrás que hacer un push forzado.',
  somePushed: {
    one: '{count} de estos commits ya se envió con push a {upstream}. Después del rebase tendrás que hacer un push forzado.',
    many: '{count} de estos commits ya se enviaron con push a {upstream}. Después del rebase tendrás que hacer un push forzado.',
    other: '{count} de estos commits ya se enviaron con push a {upstream}. Después del rebase tendrás que hacer un push forzado.',
  },
  editStops: 'El rebase se detiene tras cada commit marcado como edit: modifícalo con amend y luego haz clic en Continuar en el banner.',
  result: {
    one: 'Resultado: {count} commit (ahora {now}). Los cambios sin commit se guardan en stash y se restauran.',
    many: 'Resultado: {count} commits (ahora {now}). Los cambios sin commit se guardan en stash y se restauran.',
    other: 'Resultado: {count} commits (ahora {now}). Los cambios sin commit se guardan en stash y se restauran.',
  },
  undoAll: 'Deshacer todos los cambios de la lista',
  startOver: 'Empezar de nuevo',
  rebasing: 'Haciendo rebase…',
  startRebasing: 'Iniciar rebase',
} satisfies Translation<typeof en>

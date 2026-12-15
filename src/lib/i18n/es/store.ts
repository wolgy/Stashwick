import type en from '../en/store'
import type { Translation } from '../types'

export default {
  loadConfigFailed: 'No se pudo cargar la configuración: {error}',
  copied: 'Copiado: {name}',
  copyFailed: 'No se pudo copiar {name}',
  notWatching: 'No se vigilan los cambios de {repo}; se comprueba cada pocos segundos',
  opFailed: 'Falló {title}:\n{error}',
  reposAdded: {
    one: 'Se añadió {count} repositorio a {workspace}',
    many: 'Se añadieron {count} repositorios a {workspace}',
    other: 'Se añadieron {count} repositorios a {workspace}',
  },
  openRepoFailed: 'No se pudo abrir el repositorio',
  repoAdded: 'Se añadió {repo} a {workspace}',
} satisfies Translation<typeof en>

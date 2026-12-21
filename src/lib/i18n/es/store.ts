import type en from '../en/store'
import type { Translation } from '../types'

export default {
  loadConfigFailed: 'No se pudo cargar la configuración: {error}',
  copied: 'Copiado: {name}',
  copyFailed: 'No se pudo copiar {name}',
  copyToast: 'Copiar el mensaje',
  toastCopied: 'Copiado',
  copyToastFailed: 'No se pudo copiar el mensaje',
  notWatching: 'No se vigilan los cambios de {repo}; se comprueba cada pocos segundos',
  opFailed: 'Falló {title}:\n{error}',
  signInTitle: 'Iniciar sesión',
  signInMessage: 'Git necesita una respuesta para continuar:',
  signInSecret: 'Contraseña, token o frase de contraseña',
  signInText: 'Respuesta',
  signIn: 'Iniciar sesión',
  signInHostTitle: 'Host desconocido',
  signInHostMessage:
    'Es la primera conexión con este host. Comprueba su huella antes de conectar: una vez aceptada, se añade a tus hosts conocidos.',
  signInConnect: 'Conectar',
  gitTooOld:
    'Stashwick necesita Git {min} o posterior, y el Git en uso es {version}: los árboles de trabajo no se muestran. Instala un Git más reciente o elige uno en Ajustes → Ejecutable de Git.',
  reposAdded: {
    one: 'Se añadió {count} repositorio a {workspace}',
    many: 'Se añadieron {count} repositorios a {workspace}',
    other: 'Se añadieron {count} repositorios a {workspace}',
  },
  openRepoFailed: 'No se pudo abrir el repositorio',
  repoAdded: 'Se añadió {repo} a {workspace}',
} satisfies Translation<typeof en>

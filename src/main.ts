import { mount } from 'svelte'
import './app.css'
import App from './App.svelte'
import { applyTheme } from './lib/store.svelte'
import { setLocale } from './lib/i18n'
import { installTooltips } from './lib/tooltip'

installTooltips()
applyTheme() // the default 'auto', until the settings are loaded
// likewise the system's language (initApp applies the setting); mounted after it so the first frame is not English
const app = setLocale('auto').then(() => mount(App, { target: document.getElementById('app')! }))

export default app

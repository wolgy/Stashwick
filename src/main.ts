import { mount } from 'svelte'
import './app.css'
import App from './App.svelte'
import { applyTheme } from './lib/store.svelte'

applyTheme() // the default 'auto', until the settings are loaded
const app = mount(App, { target: document.getElementById('app')! })

export default app

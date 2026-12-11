import { init, mount } from 'imp'
import { root } from './app.js'
import dark from './theme-dark.js'
import light from './theme.js'

await init({ themes: ['system', light, dark], theme: 'system', persist: true })

mount('#app', root())

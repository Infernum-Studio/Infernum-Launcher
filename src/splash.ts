import { createApp } from 'vue'
import Splash from './Splash.vue'
import { i18n } from './i18n'
import { trackKeyboard } from './keyboard'
import './style.css'

trackKeyboard()

createApp(Splash).use(i18n).mount('#app')

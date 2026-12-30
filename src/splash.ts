import { createApp } from 'vue'
import Splash from './Splash.vue'
import { i18n } from './i18n'
import './style.css'

createApp(Splash).use(i18n).mount('#app')

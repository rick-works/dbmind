import { createRouter, createWebHashHistory } from 'vue-router'
import MainView from '../modules/data/MainView.vue'

const PlatformView = () => import('../modules/platform/PlatformView.vue')
const ApiTestView = () => import('../modules/apitest/ApiTestView.vue')
const ToolsView = () => import('../modules/tools/ToolsView.vue')
const NotesView = () => import('../modules/notes/NotesView.vue')

const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: '/', redirect: '/platform' },
    { path: '/platform', component: PlatformView },
    { path: '/main', component: MainView },
    { path: '/api-test', component: ApiTestView },
    { path: '/tools', component: ToolsView },
    { path: '/notes', component: NotesView }
  ]
})

export default router

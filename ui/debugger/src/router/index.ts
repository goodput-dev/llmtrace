import { createRouter, createWebHistory } from 'vue-router'
import type { RouteRecordRaw } from 'vue-router'

const routes: RouteRecordRaw[] = [
  {
    path: '/',
    name: 'home',
    component: () => import('@/views/HomeView.vue'),
  },
  {
    path: '/traces',
    name: 'traces',
    component: () => import('@/views/TracesView.vue'),
  },
  {
    path: '/trace/:id',
    name: 'trace-detail',
    component: () => import('@/views/TraceDetailView.vue'),
  },
  {
    path: '/live',
    name: 'live-tail',
    component: () => import('@/views/LiveTailView.vue'),
  },
  {
    path: '/query',
    name: 'sql-query',
    component: () => import('@/views/SqlQueryView.vue'),
  },
  {
    path: '/share/:linkId',
    name: 'shared-trace',
    component: () => import('@/views/PublicTraceView.vue'),
    meta: { public: true },
  },
]

const router = createRouter({
  history: createWebHistory(import.meta.env.BASE_URL),
  routes,
})

export default router

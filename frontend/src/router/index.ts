import { createRouter, createWebHistory } from 'vue-router';
import EntryView from '../components/EntryView.vue';
import MeetingView from '../components/MeetingView.vue';

const router = createRouter({
  history: createWebHistory(import.meta.env.BASE_URL),
  routes: [
    {
      path: '/',
      name: 'entry',
      component: EntryView,
    },
    {
      path: '/meeting/:room',
      name: 'meeting',
      component: MeetingView,
      props: true,
    },
  ],
});

export default router;
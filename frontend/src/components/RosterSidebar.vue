<script setup lang="ts">
import { ref, computed } from 'vue';
import ChatPanel from './ChatPanel.vue';

interface Props {
  participants: Array<{
    peer_id: string;
    display_name: string;
    role: string;
    muted: boolean;
    camera_on: boolean;
    screen_share: boolean;
    connected: boolean;
  }>;
  currentPeerId: string;
  chatMessages: Array<{
    id: string;
    sender_id: string;
    sender_name: string;
    sender_role: string;
    content: string;
    timestamp: number;
  }>;
  isChatOpen: boolean;
  unreadCount: number;
  hasScrolledUp: boolean;
}

interface Emits {
  'toggle-chat': [open: boolean];
  'send-chat': [message: string];
  'scroll': [scrolled: boolean];
  'mark-read': [];
}

const props = defineProps<Props>();
const emit = defineEmits<Emits>();

const chatToggleRef = ref<HTMLButtonElement>();

function getParticipantStateLabels(participant: typeof props.participants[0]): string {
  const labels = [participant.role === 'host' ? 'Host' : 'Guest'];
  labels.push(participant.muted ? 'Mic off' : 'Mic on');
  labels.push(participant.camera_on ? 'Camera on' : 'Camera off');
  if (participant.screen_share) labels.push('Sharing screen');
  return labels.join(' / ');
}

function getInitials(name: string): string {
  return (name || '?').trim().slice(0, 1).toUpperCase();
}

function toggleChat() {
  emit('toggle-chat', !props.isChatOpen);
}
</script>

<template>
  <div class="roster">
    <div class="roster-head">
      <h2 id="rosterTitle">People</h2>
      <div class="chat-toggle-wrapper">
        <button
          ref="chatToggleRef"
          id="chatToggle"
          class="chat-toggle-btn has-tooltip"
          type="button"
          :aria-label="isChatOpen ? 'Close chat' : 'Open chat'"
          :aria-expanded="isChatOpen"
          aria-controls="chatPanel"
          :data-tooltip="isChatOpen ? 'Close chat' : 'Chat'"
          @click="toggleChat"
        >
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"></path>
          </svg>
          <span v-if="unreadCount > 0" class="chat-unread-badge" aria-live="polite" aria-atomic="true">
            {{ unreadCount > 99 ? '99+' : unreadCount }}
          </span>
        </button>
      </div>
    </div>

    <ul id="participantList" class="participant-list">
      <li v-for="participant in participants" :key="participant.peer_id" class="participant">
        <span class="avatar" aria-hidden="true">{{ getInitials(participant.display_name) }}</span>
        <div class="participant-copy">
          <div class="participant-name">
            {{ participant.display_name }}{{ participant.peer_id === currentPeerId ? ' (you)' : '' }}
          </div>
          <div class="participant-state">{{ getParticipantStateLabels(participant) }}</div>
        </div>
      </li>
    </ul>

    <ChatPanel
      id="chatPanel"
      :messages="chatMessages"
      :is-open="isChatOpen"
      :has-scrolled-up="hasScrolledUp"
      @send="emit('send-chat', $event)"
      @scroll="emit('scroll', $event)"
      @mark-read="emit('mark-read')"
      @close="emit('toggle-chat', false)"
    />
  </div>
</template>

<style scoped>
/* Uses global styles from components.css */
</style>
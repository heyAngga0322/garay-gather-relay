<script setup lang="ts">
import { ref, onMounted, watch, nextTick } from 'vue';

interface Props {
  messages: Array<{
    id: string;
    sender_id: string;
    sender_name: string;
    sender_role: string;
    content: string;
    timestamp: number;
  }>;
  isOpen: boolean;
  hasScrolledUp: boolean;
}

interface Emits {
  send: [message: string];
  scroll: [scrolled: boolean];
  'mark-read': [];
  close: [];
}

const props = defineProps<Props>();
const emit = defineEmits<Emits>();

const chatMessagesRef = ref<HTMLDivElement>();
const chatInputRef = ref<HTMLInputElement>();
const chatFormRef = ref<HTMLFormElement>();

const inputValue = ref('');
const isSending = ref(false);

function formatTimestamp(timestamp: number): string {
  const date = new Date(timestamp);
  return date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
}

function escapeHtml(text: string): string {
  const div = document.createElement('div');
  div.textContent = text;
  return div.innerHTML;
}

function isOwnMessage(message: typeof props.messages[0]): boolean {
  // We don't have currentPeerId here, so we check if sender_id matches a pattern
  // The parent will filter or we can pass currentPeerId as prop
  // For now, we'll add a prop for currentPeerId
  return false; // Will be overridden by parent binding
}

function scrollToBottom() {
  if (chatMessagesRef.value) {
    chatMessagesRef.value.scrollTop = chatMessagesRef.value.scrollHeight;
  }
}

function handleScroll(event: Event) {
  const target = event.target as HTMLDivElement;
  const { scrollTop, scrollHeight, clientHeight } = target;
  const scrolled = scrollTop + clientHeight < scrollHeight - 20;
  emit('scroll', scrolled);
}

async function handleSubmit(event: Event) {
  event.preventDefault();
  const content = inputValue.value.trim();
  if (!content) return;
  if (content.length > 1000) return;

  emit('send', content);
  inputValue.value = '';
  await nextTick();
  scrollToBottom();
}

function handleClose() {
  emit('close');
}

watch(() => props.messages, () => {
  if (!props.hasScrolledUp) {
    nextTick(scrollToBottom);
  }
}, { deep: true });

watch(() => props.isOpen, (open) => {
  if (open) {
    emit('mark-read');
    nextTick(() => {
      chatInputRef.value?.focus();
      scrollToBottom();
    });
  }
});
</script>

<template>
  <div
    id="chatPanel"
    class="chat-panel"
    :class="{ collapsed: !isOpen }"
    aria-label="Meeting chat"
    role="region"
  >
    <div
      ref="chatMessagesRef"
      class="chat-messages"
      id="chatMessages"
      role="log"
      aria-live="polite"
      aria-label="Chat messages"
      @scroll="handleScroll"
    >
      <div
        v-for="message in messages"
        :key="message.id"
        class="chat-message"
        :class="{ own: message.sender_id === 'self', other: message.sender_id !== 'self', system: false }"
      >
        <div class="chat-message-header">
          <span class="chat-sender-name">
            {{ escapeHtml(message.sender_name) }}
          </span>
          <span class="chat-sender-role">{{ escapeHtml(message.sender_role) }}</span>
          <span class="chat-timestamp">{{ formatTimestamp(message.timestamp) }}</span>
        </div>
        <div class="chat-message-content">{{ escapeHtml(message.content) }}</div>
      </div>
    </div>

    <form ref="chatFormRef" class="chat-input-form" @submit="handleSubmit" aria-label="Send message">
      <input
        ref="chatInputRef"
        type="text"
        id="chatInput"
        v-model="inputValue"
        placeholder="Type a message..."
        maxlength="1000"
        autocomplete="off"
        aria-label="Chat message"
        @keydown.enter.exact="handleSubmit"
      />
      <button type="submit" id="chatSend" :disabled="!inputValue.trim() || isSending">
        Send
      </button>
    </form>
  </div>
</template>

<style scoped>
/* Uses global styles from components.css */
</style>
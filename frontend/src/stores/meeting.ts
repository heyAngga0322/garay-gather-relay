import { defineStore } from 'pinia';
import { ref, computed } from 'vue';
import type { ChatMessage, LayoutMode, ConnectionStatus, UserRole, MeetingConfig, EntryFormData } from '../types';

export const useMeetingStore = defineStore('meeting', () => {
  // Room & identity
  const roomId = ref<string>('');
  const ticket = ref<string>('');
  const peerId = ref<string>('');
  const role = ref<UserRole>('guest');
  const displayName = ref<string>('');

  // UI state
  const layout = ref<LayoutMode>('grid');
  const pinnedPeerId = ref<string>('');
  const isChatOpen = ref(false);
  const unreadChatCount = ref(0);
  const hasScrolledUp = ref(false);
  const connectionStatus = ref<ConnectionStatus>('connecting');

  // Reconnect state
  const reconnectAttempts = ref(0);
  const isReconnecting = ref(false);
  const isLeaving = ref(false);
  const peerRebuildInProgress = ref(false);

  // Chat
  const chatMessages = ref<ChatMessage[]>([]);

  // Error/status messages
  const entryError = ref<string>('');
  const meetingError = ref<string>('');
  const entryErrorIsError = ref(false);
  const meetingErrorIsError = ref(false);

  // Computed
  const isHost = computed(() => role.value === 'host');
  const isConnected = computed(() => connectionStatus.value === 'connected');
  const canReconnect = computed(() => reconnectAttempts.value < 5 && !isLeaving.value);

  // Entry form
  const entryForm = ref<EntryFormData>({
    displayName: '',
    roomInput: '',
  });

  // Setters
  function setConfig(config: MeetingConfig) {
    roomId.value = config.roomId;
    ticket.value = config.ticket;
    displayName.value = config.displayName;
    if (config.peerId) peerId.value = config.peerId;
    if (config.role) role.value = config.role;
  }

  function setPeerId(id: string) {
    peerId.value = id;
  }

  function setRole(r: UserRole) {
    role.value = r;
  }

  function setLayout(mode: LayoutMode) {
    layout.value = mode;
  }

  function setPinnedPeerId(id: string) {
    pinnedPeerId.value = id;
  }

  function togglePin(peerId: string) {
    pinnedPeerId.value = pinnedPeerId.value === peerId ? '' : peerId;
  }

  function setConnectionStatus(status: ConnectionStatus) {
    connectionStatus.value = status;
  }

  function incrementReconnectAttempts() {
    reconnectAttempts.value++;
  }

  function resetReconnectAttempts() {
    reconnectAttempts.value = 0;
  }

  function setReconnecting(reconnecting: boolean) {
    isReconnecting.value = reconnecting;
  }

  function setLeaving(leaving: boolean) {
    isLeaving.value = leaving;
  }

  function setPeerRebuildInProgress(inProgress: boolean) {
    peerRebuildInProgress.value = inProgress;
  }

  // Chat
  function addChatMessage(message: ChatMessage) {
    chatMessages.value.push(message);
    // Keep max 100 messages
    if (chatMessages.value.length > 100) {
      chatMessages.value = chatMessages.value.slice(-100);
    }
    if (!isChatOpen.value && message.sender_id !== peerId.value) {
      unreadChatCount.value = Math.min(unreadChatCount.value + 1, 99);
    }
  }

  function clearChatMessages() {
    chatMessages.value = [];
    unreadChatCount.value = 0;
    hasScrolledUp.value = false;
  }

  function setChatOpen(open: boolean) {
    isChatOpen.value = open;
    if (open) {
      unreadChatCount.value = 0;
      hasScrolledUp.value = false;
    }
  }

  function setHasScrolledUp(scrolled: boolean) {
    hasScrolledUp.value = scrolled;
  }

  function markChatRead() {
    unreadChatCount.value = 0;
  }

  // Error/status
  function setEntryError(message: string, isError = false) {
    entryError.value = message;
    entryErrorIsError.value = isError;
  }

  function clearEntryError() {
    entryError.value = '';
    entryErrorIsError.value = false;
  }

  function setMeetingError(message: string, isError = false) {
    meetingError.value = message;
    meetingErrorIsError.value = isError;
  }

  function clearMeetingError() {
    meetingError.value = '';
    meetingErrorIsError.value = false;
  }

  // Entry form
  function setEntryForm(form: Partial<EntryFormData>) {
    entryForm.value = { ...entryForm.value, ...form };
  }

  function clearEntryForm() {
    entryForm.value = { displayName: '', roomInput: '' };
  }

  // Reset for reconnect
  function resetForReconnect() {
    peerId.value = '';
    role.value = 'guest';
    layout.value = 'grid';
    pinnedPeerId.value = '';
    connectionStatus.value = 'reconnecting';
    clearChatMessages();
  }

  // Full reset
  function reset() {
    roomId.value = '';
    ticket.value = '';
    peerId.value = '';
    role.value = 'guest';
    displayName.value = '';
    layout.value = 'grid';
    pinnedPeerId.value = '';
    isChatOpen.value = false;
    unreadChatCount.value = 0;
    hasScrolledUp.value = false;
    connectionStatus.value = 'connecting';
    reconnectAttempts.value = 0;
    isReconnecting.value = false;
    isLeaving.value = false;
    peerRebuildInProgress.value = false;
    chatMessages.value = [];
    entryError.value = '';
    meetingError.value = '';
    entryErrorIsError.value = false;
    meetingErrorIsError.value = false;
    entryForm.value = { displayName: '', roomInput: '' };
  }

  return {
    // State
    roomId,
    ticket,
    peerId,
    role,
    displayName,
    layout,
    pinnedPeerId,
    isChatOpen,
    unreadChatCount,
    hasScrolledUp,
    connectionStatus,
    reconnectAttempts,
    isReconnecting,
    isLeaving,
    peerRebuildInProgress,
    chatMessages,
    entryError,
    meetingError,
    entryErrorIsError,
    meetingErrorIsError,
    entryForm,

    // Computed
    isHost,
    isConnected,
    canReconnect,

    // Methods
    setConfig,
    setPeerId,
    setRole,
    setLayout,
    setPinnedPeerId,
    togglePin,
    setConnectionStatus,
    incrementReconnectAttempts,
    resetReconnectAttempts,
    setReconnecting,
    setLeaving,
    setPeerRebuildInProgress,
    addChatMessage,
    clearChatMessages,
    setChatOpen,
    setHasScrolledUp,
    markChatRead,
    setEntryError,
    clearEntryError,
    setMeetingError,
    clearMeetingError,
    setEntryForm,
    clearEntryForm,
    resetForReconnect,
    reset,
  };
});
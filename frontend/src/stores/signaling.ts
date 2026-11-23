import { defineStore } from 'pinia';
import { ref, computed } from 'vue';
import type { SignalMessage, ParticipantState } from '../types';

export const useSignalingStore = defineStore('signaling', () => {
  // Connection state
  const ws = ref<WebSocket | null>(null);
  const status = ref<'connecting' | 'open' | 'closed' | 'error'>('closed');
  const messageQueue = ref<Promise<void>>(Promise.resolve());

  // Identity (server-assigned after welcome)
  const peerId = ref<string>('');
  const role = ref<'host' | 'guest'>('guest');
  const roomId = ref<string>('');
  const displayName = ref<string>('');

  // Participants roster
  const participants = ref<Map<string, ParticipantState>>(new Map());

  // Event handlers
  const handlers = ref<Map<SignalMessage['type'], ((msg: SignalMessage) => void)[]>>(new Map());

  // Computed
  const participantList = computed(() => Array.from(participants.value.values()));
  const connectedParticipants = computed(() =>
    participantList.value.filter(p => p.connected !== false)
  );
  const otherParticipants = computed(() =>
    connectedParticipants.value.filter(p => p.peer_id !== peerId.value)
  );
  const host = computed(() =>
    connectedParticipants.value.find(p => p.role === 'host')
  );

  // WebSocket connection
  function connect(url: string) {
    if (ws.value?.readyState === WebSocket.OPEN) return;

    status.value = 'connecting';
    const socket = new WebSocket(url);
    ws.value = socket;

    socket.addEventListener('open', () => {
      if (ws.value !== socket) return;
      status.value = 'open';
      console.log('[Signaling] WebSocket connected');
    });

    socket.addEventListener('message', (event) => {
      if (ws.value !== socket) return;
      try {
        const message = JSON.parse(event.data) as SignalMessage;
        enqueueMessage(message);
      } catch (error) {
        console.error('[Signaling] Failed to parse message:', error);
      }
    });

    socket.addEventListener('close', () => {
      if (ws.value !== socket) return;
      status.value = 'closed';
      console.log('[Signaling] WebSocket closed');
    });

    socket.addEventListener('error', () => {
      if (ws.value !== socket) return;
      status.value = 'error';
      console.error('[Signaling] WebSocket error');
    });
  }

  function disconnect() {
    if (ws.value) {
      ws.value.close();
      ws.value = null;
    }
    status.value = 'closed';
  }

  function send(message: object) {
    if (ws.value?.readyState === WebSocket.OPEN) {
      ws.value.send(JSON.stringify(message));
    }
  }

  // Message queue for ordered processing
  function enqueueMessage(message: SignalMessage) {
    messageQueue.value = messageQueue.value.then(() => handleMessage(message)).catch((error) => {
      console.error('[Signaling] Message handling failed:', error);
    });
  }

  async function handleMessage(message: SignalMessage) {
    // Server overwrites these fields - trust server values
    if (message.peer_id) {
      // Only update peerId on welcome
      if (message.type === 'welcome') {
        peerId.value = message.peer_id;
        role.value = (message.role as 'host' | 'guest') || 'guest';
      }
    }

    // Call registered handlers
    const typeHandlers = handlers.value.get(message.type) || [];
    for (const handler of typeHandlers) {
      try {
        handler(message);
      } catch (error) {
        console.error(`[Signaling] Handler error for ${message.type}:`, error);
      }
    }
  }

  // Handler registration
  function on(type: SignalMessage['type'], handler: (msg: SignalMessage) => void) {
    const existing = handlers.value.get(type) || [];
    existing.push(handler);
    handlers.value.set(type, existing);

    // Return unsubscribe function
    return () => {
      const list = handlers.value.get(type) || [];
      const index = list.indexOf(handler);
      if (index > -1) list.splice(index, 1);
    };
  }

  function off(type: SignalMessage['type'], handler: (msg: SignalMessage) => void) {
    const list = handlers.value.get(type) || [];
    const index = list.indexOf(handler);
    if (index > -1) list.splice(index, 1);
  }

  // Participant management
  function setParticipants(list: ParticipantState[]) {
    const next = new Map(list.filter(p => p.connected !== false).map(p => [p.peer_id, p]));
    if (peerId.value && !next.has(peerId.value)) {
      next.set(peerId.value, participants.value.get(peerId.value) || {
        peer_id: peerId.value,
        display_name: displayName.value,
        role: role.value,
        muted: false,
        camera_on: true,
        screen_share: false,
        admitted: true,
        connected: true,
      });
    }
    participants.value = next;
  }

  function addOrUpdateParticipant(participant: ParticipantState) {
    if (participant.peer_id === peerId.value) {
      participant.display_name = displayName.value;
      participant.role = role.value;
    }
    participants.value.set(participant.peer_id, participant);
  }

  function removeParticipant(peerId: string) {
    participants.value.delete(peerId);
  }

  function updateLocalState(updates: Partial<ParticipantState>) {
    const local = participants.value.get(peerId.value);
    if (local) {
      participants.value.set(peerId.value, { ...local, ...updates });
    }
  }

  // Reset for reconnect
  function resetForReconnect() {
    participants.value.clear();
    peerId.value = '';
    role.value = 'guest';
  }

  function reset() {
    disconnect();
    participants.value.clear();
    peerId.value = '';
    role.value = 'guest';
    roomId.value = '';
    displayName.value = '';
    handlers.value.clear();
    messageQueue.value = Promise.resolve();
  }

  return {
    // State
    ws,
    status,
    peerId,
    role,
    roomId,
    displayName,
    participants,

    // Computed
    participantList,
    connectedParticipants,
    otherParticipants,
    host,

    // Methods
    connect,
    disconnect,
    send,
    on,
    off,
    setParticipants,
    addOrUpdateParticipant,
    removeParticipant,
    updateLocalState,
    resetForReconnect,
    reset,
  };
});
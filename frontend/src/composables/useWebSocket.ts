import { ref, onUnmounted, type Ref } from 'vue';
import type { SignalMessage } from '../types';

export interface UseWebSocketReturn {
  ws: Ref<WebSocket | null>;
  status: Ref<'connecting' | 'open' | 'closed' | 'error'>;
  connect: (url: string) => void;
  disconnect: () => void;
  send: (message: object) => void;
  onMessage: (handler: (message: SignalMessage) => void) => () => void;
  onOpen: (handler: () => void) => () => void;
  onClose: (handler: () => void) => () => void;
  onError: (handler: (event: Event) => void) => () => void;
}

export function useWebSocket(): UseWebSocketReturn {
  const ws = ref<WebSocket | null>(null);
  const status = ref<'connecting' | 'open' | 'closed' | 'error'>('closed');

  const messageHandlers = ref<Set<(message: SignalMessage) => void>>(new Set());
  const openHandlers = ref<Set<() => void>>(new Set());
  const closeHandlers = ref<Set<() => void>>(new Set());
  const errorHandlers = ref<Set<(event: Event) => void>>(new Set());

  let messageQueue: Promise<void> = Promise.resolve();

  function connect(url: string) {
    if (ws.value?.readyState === WebSocket.OPEN || ws.value?.readyState === WebSocket.CONNECTING) {
      return;
    }

    status.value = 'connecting';
    const socket = new WebSocket(url);
    ws.value = socket;

    socket.addEventListener('open', () => {
      if (ws.value !== socket) return;
      status.value = 'open';
      for (const handler of openHandlers.value) {
        try { handler(); } catch (e) { console.error('[WS] Open handler error:', e); }
      }
    });

    socket.addEventListener('message', (event) => {
      if (ws.value !== socket) return;
      try {
        const message = JSON.parse(event.data) as SignalMessage;
        enqueueMessage(message);
      } catch (error) {
        console.error('[WS] Failed to parse message:', error);
      }
    });

    socket.addEventListener('close', () => {
      if (ws.value !== socket) return;
      status.value = 'closed';
      for (const handler of closeHandlers.value) {
        try { handler(); } catch (e) { console.error('[WS] Close handler error:', e); }
      }
    });

    socket.addEventListener('error', (event) => {
      if (ws.value !== socket) return;
      status.value = 'error';
      for (const handler of errorHandlers.value) {
        try { handler(event); } catch (e) { console.error('[WS] Error handler error:', e); }
      }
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

  function enqueueMessage(message: SignalMessage) {
    messageQueue = messageQueue.then(() => {
      for (const handler of messageHandlers.value) {
        try { handler(message); } catch (e) { console.error('[WS] Message handler error:', e); }
      }
    }).catch((error) => {
      console.error('[WS] Message queue error:', error);
    });
  }

  function onMessage(handler: (message: SignalMessage) => void) {
    messageHandlers.value.add(handler);
    return () => messageHandlers.value.delete(handler);
  }

  function onOpen(handler: () => void) {
    openHandlers.value.add(handler);
    return () => openHandlers.value.delete(handler);
  }

  function onClose(handler: () => void) {
    closeHandlers.value.add(handler);
    return () => closeHandlers.value.delete(handler);
  }

  function onError(handler: (event: Event) => void) {
    errorHandlers.value.add(handler);
    return () => errorHandlers.value.delete(handler);
  }

  onUnmounted(() => {
    disconnect();
  });

  return {
    ws,
    status,
    connect,
    disconnect,
    send,
    onMessage,
    onOpen,
    onClose,
    onError,
  };
}
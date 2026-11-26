import { ref, type Ref } from 'vue';
import type { MeetingConfig } from '../types';

export interface ReconnectConfig {
  maxAttempts: number;
  baseDelayMs: number;
  maxDelayMs: number;
  getFreshTicket: (roomId: string, displayName: string) => Promise<string>;
  onReconnecting: (attempt: number, maxAttempts: number) => void;
  onReconnected: () => void;
  onFailed: () => void;
}

export interface UseReconnectReturn {
  reconnectAttempts: Ref<number>;
  isReconnecting: Ref<boolean>;
  reconnect: (config: MeetingConfig & ReconnectConfig) => Promise<void>;
  cancel: () => void;
  reset: () => void;
}

export function useReconnect(): UseReconnectReturn {
  const reconnectAttempts = ref(0);
  const isReconnecting = ref(false);
  let reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  let abortController: AbortController | null = null;

  function calculateDelay(attempt: number, baseDelay: number, maxDelay: number): number {
    return Math.min(baseDelay * Math.pow(2, attempt - 1), maxDelay);
  }

  async function reconnect(config: MeetingConfig & ReconnectConfig): Promise<void> {
    if (isReconnecting.value) return;

    const {
      maxAttempts = 5,
      baseDelayMs = 500,
      maxDelayMs = 8000,
      getFreshTicket,
      onReconnecting,
      onReconnected,
      onFailed,
    } = config;

    isReconnecting.value = true;
    abortController = new AbortController();

    while (reconnectAttempts.value < maxAttempts && !abortController.signal.aborted) {
      reconnectAttempts.value++;
      const attempt = reconnectAttempts.value;

      onReconnecting(attempt, maxAttempts);

      const delay = calculateDelay(attempt, baseDelayMs, maxDelayMs);
      await new Promise<void>((resolve) => {
        reconnectTimer = setTimeout(resolve, delay);
      });

      if (abortController.signal.aborted) break;

      try {
        const freshTicket = await getFreshTicket(config.roomId, config.displayName);
        if (!freshTicket) throw new Error('No fresh ticket received');

        // Success - the caller should handle the actual reconnection with the new ticket
        isReconnecting.value = false;
        onReconnected();
        return;
      } catch (error) {
        console.error(`[Reconnect] Attempt ${attempt} failed:`, error);
        if (attempt >= maxAttempts) break;
      }
    }

    // All attempts failed
    isReconnecting.value = false;
    onFailed();
  }

  function cancel(): void {
    if (reconnectTimer) {
      clearTimeout(reconnectTimer);
      reconnectTimer = null;
    }
    if (abortController) {
      abortController.abort();
      abortController = null;
    }
    isReconnecting.value = false;
  }

  function reset(): void {
    cancel();
    reconnectAttempts.value = 0;
  }

  return {
    reconnectAttempts,
    isReconnecting,
    reconnect,
    cancel,
    reset,
  };
}
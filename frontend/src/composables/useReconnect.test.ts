import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { useReconnect } from './useReconnect';
import type { MeetingConfig } from '../types';

describe('useReconnect', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.clearAllMocks();
  });

  it('initializes with correct default state', () => {
    const { reconnectAttempts, isReconnecting } = useReconnect();
    expect(reconnectAttempts.value).toBe(0);
    expect(isReconnecting.value).toBe(false);
  });

  it('reconnect attempts reconnection with exponential backoff', async () => {
    const { reconnect, reconnectAttempts, isReconnecting } = useReconnect();
    const getFreshTicket = vi.fn().mockResolvedValue('new-ticket');
    const onReconnecting = vi.fn();
    const onReconnected = vi.fn();
    const onFailed = vi.fn();

    const config: MeetingConfig & {
      maxAttempts: number;
      baseDelayMs: number;
      maxDelayMs: number;
      getFreshTicket: typeof getFreshTicket;
      onReconnecting: typeof onReconnecting;
      onReconnected: typeof onReconnected;
      onFailed: typeof onFailed;
    } = {
      roomId: 'test-room',
      displayName: 'Test User',
      maxAttempts: 3,
      baseDelayMs: 100,
      maxDelayMs: 1000,
      getFreshTicket,
      onReconnecting,
      onReconnected,
      onFailed,
    };

    const reconnectPromise = reconnect(config);

    // First attempt
    expect(isReconnecting.value).toBe(true);
    expect(reconnectAttempts.value).toBe(1);
    expect(onReconnecting).toHaveBeenCalledWith(1, 3);

    // Advance timer by base delay
    await vi.advanceTimersByTimeAsync(100);

    // Should succeed on first attempt
    await reconnectPromise;

    expect(getFreshTicket).toHaveBeenCalledWith('test-room', 'Test User');
    expect(onReconnected).toHaveBeenCalled();
    expect(isReconnecting.value).toBe(false);
    expect(reconnectAttempts.value).toBe(1);
  });

  it('reconnect retries on failure with exponential backoff', async () => {
    const { reconnect, reconnectAttempts, isReconnecting } = useReconnect();
    const getFreshTicket = vi.fn()
      .mockRejectedValueOnce(new Error('Failed'))
      .mockResolvedValueOnce('new-ticket');
    const onReconnecting = vi.fn();
    const onReconnected = vi.fn();
    const onFailed = vi.fn();

    const config: MeetingConfig & {
      maxAttempts: number;
      baseDelayMs: number;
      maxDelayMs: number;
      getFreshTicket: typeof getFreshTicket;
      onReconnecting: typeof onReconnecting;
      onReconnected: typeof onReconnected;
      onFailed: typeof onFailed;
    } = {
      roomId: 'test-room',
      displayName: 'Test User',
      maxAttempts: 3,
      baseDelayMs: 100,
      maxDelayMs: 1000,
      getFreshTicket,
      onReconnecting,
      onReconnected,
      onFailed,
    };

    const reconnectPromise = reconnect(config);

    // First attempt fails
    expect(reconnectAttempts.value).toBe(1);
    expect(onReconnecting).toHaveBeenCalledWith(1, 3);
    await vi.advanceTimersByTimeAsync(100);

    // Second attempt succeeds
    await vi.advanceTimersByTimeAsync(200); // 100 * 2^1 = 200

    await reconnectPromise;

    expect(getFreshTicket).toHaveBeenCalledTimes(2);
    expect(onReconnecting).toHaveBeenCalledTimes(2);
    expect(onReconnected).toHaveBeenCalled();
    expect(isReconnecting.value).toBe(false);
    expect(reconnectAttempts.value).toBe(2);
  });

  it('reconnect calls onFailed after max attempts', async () => {
    const { reconnect, reconnectAttempts, isReconnecting } = useReconnect();
    const getFreshTicket = vi.fn().mockRejectedValue(new Error('Failed'));
    const onReconnecting = vi.fn();
    const onReconnected = vi.fn();
    const onFailed = vi.fn();

    const config: MeetingConfig & {
      maxAttempts: number;
      baseDelayMs: number;
      maxDelayMs: number;
      getFreshTicket: typeof getFreshTicket;
      onReconnecting: typeof onReconnecting;
      onReconnected: typeof onReconnected;
      onFailed: typeof onFailed;
    } = {
      roomId: 'test-room',
      displayName: 'Test User',
      maxAttempts: 2,
      baseDelayMs: 100,
      maxDelayMs: 1000,
      getFreshTicket,
      onReconnecting,
      onReconnected,
      onFailed,
    };

    const reconnectPromise = reconnect(config);

    // First attempt
    expect(reconnectAttempts.value).toBe(1);
    await vi.advanceTimersByTimeAsync(100);

    // Second attempt
    expect(reconnectAttempts.value).toBe(2);
    await vi.advanceTimersByTimeAsync(200);

    await reconnectPromise;

    expect(getFreshTicket).toHaveBeenCalledTimes(2);
    expect(onReconnecting).toHaveBeenCalledTimes(2);
    expect(onReconnected).not.toHaveBeenCalled();
    expect(onFailed).toHaveBeenCalled();
    expect(isReconnecting.value).toBe(false);
    expect(reconnectAttempts.value).toBe(2);
  });

  it('cancel aborts reconnection', async () => {
    const { reconnect, cancel, isReconnecting, reconnectAttempts } = useReconnect();
    let resolveTicket: (value: string) => void;
    let rejectTicket: (reason: Error) => void;
    const ticketPromise = new Promise<string>((resolve, reject) => {
      resolveTicket = resolve;
      rejectTicket = reject;
    });
    const getFreshTicket = vi.fn().mockReturnValue(ticketPromise);
    const onReconnecting = vi.fn();
    const onReconnected = vi.fn();
    const onFailed = vi.fn();

    const config: MeetingConfig & {
      maxAttempts: number;
      baseDelayMs: number;
      maxDelayMs: number;
      getFreshTicket: typeof getFreshTicket;
      onReconnecting: typeof onReconnecting;
      onReconnected: typeof onReconnected;
      onFailed: typeof onFailed;
    } = {
      roomId: 'test-room',
      displayName: 'Test User',
      maxAttempts: 5,
      baseDelayMs: 100,
      maxDelayMs: 1000,
      getFreshTicket,
      onReconnecting,
      onReconnected,
      onFailed,
    };

    const reconnectPromise = reconnect(config);

    expect(isReconnecting.value).toBe(true);
    expect(reconnectAttempts.value).toBe(1);

    // Advance timer to let the first delay complete
    await vi.advanceTimersByTimeAsync(100);

    // Now cancel - the reconnect function should check abort signal after delay
    cancel();

    expect(isReconnecting.value).toBe(false);
    expect(onFailed).not.toHaveBeenCalled();
    expect(onReconnected).not.toHaveBeenCalled();

    // Reject the ticket so the reconnect function can catch the error and check abort signal
    rejectTicket!(new Error('Cancelled'));

    // Wait for reconnect promise to settle
    await reconnectPromise.catch(() => {});
  });

  it('reset clears state', async () => {
    const { reconnect, reset, reconnectAttempts, isReconnecting } = useReconnect();
    const getFreshTicket = vi.fn().mockResolvedValue('new-ticket');
    const onReconnecting = vi.fn();
    const onReconnected = vi.fn();
    const onFailed = vi.fn();

    const config: MeetingConfig & {
      maxAttempts: number;
      baseDelayMs: number;
      maxDelayMs: number;
      getFreshTicket: typeof getFreshTicket;
      onReconnecting: typeof onReconnecting;
      onReconnected: typeof onReconnected;
      onFailed: typeof onFailed;
    } = {
      roomId: 'test-room',
      displayName: 'Test User',
      maxAttempts: 3,
      baseDelayMs: 100,
      maxDelayMs: 1000,
      getFreshTicket,
      onReconnecting,
      onReconnected,
      onFailed,
    };

    const reconnectPromise = reconnect(config);
    // Advance timer for the delay
    await vi.advanceTimersByTimeAsync(100);
    await reconnectPromise;
    expect(reconnectAttempts.value).toBe(1);

    reset();

    expect(reconnectAttempts.value).toBe(0);
    expect(isReconnecting.value).toBe(false);
  });

  it('does not start new reconnect if already reconnecting (concurrent calls)', async () => {
    const { reconnect, isReconnecting, reconnectAttempts } = useReconnect();
    const getFreshTicket = vi.fn().mockResolvedValue('new-ticket');
    const onReconnecting = vi.fn();
    const onReconnected = vi.fn();
    const onFailed = vi.fn();

    const config: MeetingConfig & {
      maxAttempts: number;
      baseDelayMs: number;
      maxDelayMs: number;
      getFreshTicket: typeof getFreshTicket;
      onReconnecting: typeof onReconnecting;
      onReconnected: typeof onReconnected;
      onFailed: typeof onFailed;
    } = {
      roomId: 'test-room',
      displayName: 'Test User',
      maxAttempts: 3,
      baseDelayMs: 100,
      maxDelayMs: 1000,
      getFreshTicket,
      onReconnecting,
      onReconnected,
      onFailed,
    };

    // Start first reconnect
    const firstReconnect = reconnect(config);
    expect(isReconnecting.value).toBe(true);
    expect(reconnectAttempts.value).toBe(1);

    // Immediately try to start another reconnect (while first is still in progress)
    // This should be ignored because isReconnecting is true
    const secondReconnect = reconnect(config);

    // Advance timer for the delay
    await vi.advanceTimersByTimeAsync(100);

    // Wait for first reconnect to complete
    await firstReconnect;
    await secondReconnect; // This should complete immediately (no-op)

    // Should have called getFreshTicket only once (second call was ignored)
    expect(getFreshTicket).toHaveBeenCalledTimes(1);
    expect(reconnectAttempts.value).toBe(1);
    expect(isReconnecting.value).toBe(false);
  });
});
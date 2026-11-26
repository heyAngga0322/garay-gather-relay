import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { createMeeting, getJoinTicket, getIceConfig, buildWsUrl, buildInviteUrl } from './api';

describe('API Utils', () => {
  const originalFetch = global.fetch;
  const originalLocation = global.location;

  beforeEach(() => {
    vi.clearAllMocks();
    global.fetch = vi.fn();
  });

  afterEach(() => {
    global.fetch = originalFetch;
    Object.defineProperty(global, 'location', { value: originalLocation, configurable: true });
  });

  describe('createMeeting', () => {
    it('calls API and returns response', async () => {
      const mockResponse = { room_id: 'room-1', invite_url: 'https://example.com/?room=room-1', host_ticket: 'ticket-123' };
      global.fetch.mockResolvedValueOnce({
        ok: true,
        json: () => Promise.resolve(mockResponse),
      });

      const result = await createMeeting('John Doe');

      expect(global.fetch).toHaveBeenCalledWith('/api/meeting', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ display_name: 'John Doe' }),
      });
      expect(result).toEqual(mockResponse);
    });

    it('throws on error response', async () => {
      global.fetch.mockResolvedValueOnce({
        ok: false,
        json: () => Promise.resolve({ error: 'Room creation failed' }),
      });

      await expect(createMeeting('John Doe')).rejects.toThrow('Room creation failed');
    });

    it('throws on network error', async () => {
      global.fetch.mockRejectedValueOnce(new Error('Network error'));

      await expect(createMeeting('John Doe')).rejects.toThrow('Network error');
    });
  });

  describe('getJoinTicket', () => {
    it('calls API and returns ticket', async () => {
      const mockResponse = { ticket: 'guest-ticket-123' };
      global.fetch.mockResolvedValueOnce({
        ok: true,
        json: () => Promise.resolve(mockResponse),
      });

      const result = await getJoinTicket('room-1', 'Jane Doe');

      expect(global.fetch).toHaveBeenCalledWith('/api/meeting/room-1/ticket', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ display_name: 'Jane Doe' }),
      });
      expect(result).toEqual(mockResponse);
    });

    it('encodes room ID in URL', async () => {
      const mockResponse = { ticket: 'guest-ticket-123' };
      global.fetch.mockResolvedValueOnce({
        ok: true,
        json: () => Promise.resolve(mockResponse),
      });

      await getJoinTicket('room with spaces', 'Jane Doe');

      expect(global.fetch).toHaveBeenCalledWith('/api/meeting/room%20with%20spaces/ticket', expect.any(Object));
    });

    it('throws on error response', async () => {
      global.fetch.mockResolvedValueOnce({
        ok: false,
        json: () => Promise.resolve({ error: 'Invalid room' }),
      });

      await expect(getJoinTicket('room-1', 'Jane Doe')).rejects.toThrow('Invalid room');
    });
  });

  describe('getIceConfig', () => {
    it('fetches ICE config', async () => {
      const mockResponse = { iceServers: [{ urls: ['stun:stun.example.com:3478'] }] };
      global.fetch.mockResolvedValueOnce({
        ok: true,
        json: () => Promise.resolve(mockResponse),
      });

      const result = await getIceConfig();

      expect(global.fetch).toHaveBeenCalledWith('/api/ice-config');
      expect(result).toEqual(mockResponse);
    });

    it('throws on error response', async () => {
      global.fetch.mockResolvedValueOnce({
        ok: false,
        json: () => Promise.resolve({ error: 'Failed' }),
      });

      await expect(getIceConfig()).rejects.toThrow('Failed to fetch ICE config');
    });
  });

  describe('buildWsUrl', () => {
    it('builds ws URL for http', () => {
      Object.defineProperty(global, 'location', {
        value: { protocol: 'http:', host: 'localhost:3000' },
        configurable: true,
      });

      const url = buildWsUrl('room-1', 'ticket-123', 'John Doe');
      expect(url).toBe('ws://localhost:3000/ws?room=room-1&ticket=ticket-123&display_name=John%20Doe');
    });

    it('builds wss URL for https', () => {
      Object.defineProperty(global, 'location', {
        value: { protocol: 'https:', host: 'example.com' },
        configurable: true,
      });

      const url = buildWsUrl('room-1', 'ticket-123', 'John Doe');
      expect(url).toBe('wss://example.com/ws?room=room-1&ticket=ticket-123&display_name=John%20Doe');
    });

    it('encodes special characters', () => {
      Object.defineProperty(global, 'location', {
        value: { protocol: 'http:', host: 'localhost:3000' },
        configurable: true,
      });

      const url = buildWsUrl('room with spaces', 'ticket&special', 'John "Doe"');
      expect(url).toContain('room=room%20with%20spaces');
      expect(url).toContain('ticket=ticket%26special');
      expect(url).toContain('display_name=John%20%22Doe%22');
    });
  });

  describe('buildInviteUrl', () => {
    it('builds invite URL with room', () => {
      Object.defineProperty(global, 'location', {
        value: { origin: 'https://example.com' },
        configurable: true,
      });

      const url = buildInviteUrl('room-1');
      expect(url).toBe('https://example.com/?room=room-1');
    });

    it('encodes room ID', () => {
      Object.defineProperty(global, 'location', {
        value: { origin: 'https://example.com' },
        configurable: true,
      });

      const url = buildInviteUrl('room with spaces');
      expect(url).toBe('https://example.com/?room=room%20with%20spaces');
    });
  });
});
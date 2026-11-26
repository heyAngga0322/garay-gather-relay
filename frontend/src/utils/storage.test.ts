import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { getDisplayName, setDisplayName, getHostTicket, setHostTicket, clearHostTicket, parseRoomFromInput, copyToClipboard } from './storage';

describe('Storage Utils', () => {
  const originalLocalStorage = global.localStorage;
  const originalSessionStorage = global.sessionStorage;
  const originalNavigator = global.navigator;

  beforeEach(() => {
    vi.clearAllMocks();

    // Mock localStorage
    const localStorageMock = {
      getItem: vi.fn(),
      setItem: vi.fn(),
      removeItem: vi.fn(),
      clear: vi.fn(),
    };
    Object.defineProperty(global, 'localStorage', { value: localStorageMock, configurable: true });

    // Mock sessionStorage
    const sessionStorageMock = {
      getItem: vi.fn(),
      setItem: vi.fn(),
      removeItem: vi.fn(),
      clear: vi.fn(),
    };
    Object.defineProperty(global, 'sessionStorage', { value: sessionStorageMock, configurable: true });
  });

  afterEach(() => {
    Object.defineProperty(global, 'localStorage', { value: originalLocalStorage, configurable: true });
    Object.defineProperty(global, 'sessionStorage', { value: originalSessionStorage, configurable: true });
    Object.defineProperty(global, 'navigator', { value: originalNavigator, configurable: true });
  });

  describe('getDisplayName', () => {
    it('returns stored display name', () => {
      localStorage.getItem.mockReturnValue('John Doe');
      expect(getDisplayName()).toBe('John Doe');
    });

    it('returns null when not set', () => {
      localStorage.getItem.mockReturnValue(null);
      expect(getDisplayName()).toBeNull();
    });

    it('handles errors gracefully', () => {
      localStorage.getItem.mockImplementation(() => { throw new Error('Storage error'); });
      expect(getDisplayName()).toBeNull();
    });
  });

  describe('setDisplayName', () => {
    it('stores trimmed display name', () => {
      setDisplayName('  John Doe  ');
      expect(localStorage.setItem).toHaveBeenCalledWith('meeting-display-name', 'John Doe');
    });

    it('handles errors gracefully', () => {
      localStorage.setItem.mockImplementation(() => { throw new Error('Storage error'); });
      expect(() => setDisplayName('John Doe')).not.toThrow();
    });
  });

  describe('getHostTicket', () => {
    it('returns stored host ticket', () => {
      sessionStorage.getItem.mockReturnValue('host-ticket-123');
      expect(getHostTicket('room-1')).toBe('host-ticket-123');
    });

    it('returns null when not set', () => {
      sessionStorage.getItem.mockReturnValue(null);
      expect(getHostTicket('room-1')).toBeNull();
    });

    it('handles errors gracefully', () => {
      sessionStorage.getItem.mockImplementation(() => { throw new Error('Storage error'); });
      expect(getHostTicket('room-1')).toBeNull();
    });
  });

  describe('setHostTicket', () => {
    it('stores host ticket with room prefix', () => {
      setHostTicket('room-1', 'host-ticket-123');
      expect(sessionStorage.setItem).toHaveBeenCalledWith('host-ticket:room-1', 'host-ticket-123');
    });

    it('handles errors gracefully', () => {
      sessionStorage.setItem.mockImplementation(() => { throw new Error('Storage error'); });
      expect(() => setHostTicket('room-1', 'ticket')).not.toThrow();
    });
  });

  describe('clearHostTicket', () => {
    it('removes host ticket', () => {
      clearHostTicket('room-1');
      expect(sessionStorage.removeItem).toHaveBeenCalledWith('host-ticket:room-1');
    });

    it('handles errors gracefully', () => {
      sessionStorage.removeItem.mockImplementation(() => { throw new Error('Storage error'); });
      expect(() => clearHostTicket('room-1')).not.toThrow();
    });
  });

  describe('parseRoomFromInput', () => {
    it('extracts room from URL with query param', () => {
      expect(parseRoomFromInput('https://example.com/?room=test-room')).toBe('test-room');
    });

    it('extracts room from URL path', () => {
      expect(parseRoomFromInput('https://example.com/meeting/test-room')).toBe('test-room');
    });

    it('returns trimmed input for plain room code', () => {
      expect(parseRoomFromInput('  test-room  ')).toBe('test-room');
    });

    it('returns empty string for empty input', () => {
      expect(parseRoomFromInput('')).toBe('');
      expect(parseRoomFromInput('   ')).toBe('');
    });

    it('handles invalid URLs gracefully', () => {
      expect(parseRoomFromInput('not-a-url')).toBe('not-a-url');
    });
  });

  describe('copyToClipboard', () => {
    it('uses navigator.clipboard.writeText when available', async () => {
      Object.defineProperty(global, 'navigator', {
        value: { clipboard: { writeText: vi.fn().mockResolvedValue(undefined) } },
        configurable: true,
      });

      await copyToClipboard('test text');
      expect(navigator.clipboard.writeText).toHaveBeenCalledWith('test text');
    });

    it('falls back to document.execCommand when clipboard API not available', async () => {
      const mockInput = { value: '', select: vi.fn(), remove: vi.fn() };
      vi.spyOn(document, 'createElement').mockReturnValue(mockInput as any);
      vi.spyOn(document.body, 'appendChild').mockImplementation(() => {});
      document.execCommand = vi.fn().mockReturnValue(true);

      Object.defineProperty(global, 'navigator', {
        value: { clipboard: undefined },
        configurable: true,
      });

      await copyToClipboard('test text');
      expect(document.execCommand).toHaveBeenCalledWith('copy');
      expect(mockInput.value).toBe('test text');
    });

    it('rejects when fallback fails', async () => {
      const mockInput = { value: '', select: vi.fn(), remove: vi.fn() };
      vi.spyOn(document, 'createElement').mockReturnValue(mockInput as any);
      vi.spyOn(document.body, 'appendChild').mockImplementation(() => {});
      document.execCommand = vi.fn().mockImplementation(() => { throw new Error('Copy failed'); });

      Object.defineProperty(global, 'navigator', {
        value: { clipboard: undefined },
        configurable: true,
      });

      await expect(copyToClipboard('test text')).rejects.toThrow('Copy failed');
    });
  });
});
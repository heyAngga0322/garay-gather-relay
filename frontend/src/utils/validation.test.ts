import { describe, it, expect } from 'vitest';
import { sanitizeDisplayName, validateDisplayName, validateChatMessage, escapeHtml, formatTimestamp, generateId } from './validation';

describe('Validation Utils', () => {
  describe('sanitizeDisplayName', () => {
    it('trims whitespace', () => {
      expect(sanitizeDisplayName('  John Doe  ')).toBe('John Doe');
    });

    it('limits to 64 characters', () => {
      const longName = 'a'.repeat(100);
      expect(sanitizeDisplayName(longName)).toHaveLength(64);
    });

    it('returns empty string for empty input', () => {
      expect(sanitizeDisplayName('')).toBe('');
      expect(sanitizeDisplayName('   ')).toBe('');
    });
  });

  describe('validateDisplayName', () => {
    it('returns valid for valid name', () => {
      expect(validateDisplayName('John Doe')).toEqual({ valid: true });
    });

    it('returns invalid for empty name', () => {
      expect(validateDisplayName('')).toEqual({ valid: false, error: 'Display name is required' });
      expect(validateDisplayName('   ')).toEqual({ valid: false, error: 'Display name is required' });
    });

    it('returns valid for name too long (sanitized to 64 chars)', () => {
      const longName = 'a'.repeat(65);
      expect(validateDisplayName(longName)).toEqual({ valid: true });
    });

    it('returns valid for exactly 64 characters', () => {
      const name = 'a'.repeat(64);
      expect(validateDisplayName(name)).toEqual({ valid: true });
    });
  });

  describe('validateChatMessage', () => {
    it('returns valid for valid message', () => {
      expect(validateChatMessage('Hello world')).toEqual({ valid: true });
    });

    it('returns invalid for empty message', () => {
      expect(validateChatMessage('')).toEqual({ valid: false, error: 'Message cannot be empty' });
      expect(validateChatMessage('   ')).toEqual({ valid: false, error: 'Message cannot be empty' });
    });

    it('returns invalid for message too long', () => {
      const longMessage = 'a'.repeat(1001);
      expect(validateChatMessage(longMessage)).toEqual({ valid: false, error: 'Message must be 1000 characters or less' });
    });

    it('returns valid for exactly 1000 characters', () => {
      const message = 'a'.repeat(1000);
      expect(validateChatMessage(message)).toEqual({ valid: true });
    });
  });

  describe('escapeHtml', () => {
    it('escapes HTML special characters', () => {
      // escapeHtml uses div.textContent = text; return div.innerHTML which escapes < > & "
      expect(escapeHtml('<script>alert(1)</script>')).toBe('&lt;script&gt;alert(1)&lt;/script&gt;');
      expect(escapeHtml('"quoted"')).toBe('"quoted"');
      // Single quotes are NOT escaped by jsdom's innerHTML
      const singleEscaped = escapeHtml("'single'");
      expect(singleEscaped).toBe("'single'");
      expect(escapeHtml('&')).toBe('&amp;');
    });

    it('returns empty string for empty input', () => {
      expect(escapeHtml('')).toBe('');
    });
  });

  describe('formatTimestamp', () => {
    it('formats timestamp to locale time string', () => {
      // Use a fixed timestamp for consistent testing
      const timestamp = new Date('2024-01-15T10:30:00Z').getTime();
      const formatted = formatTimestamp(timestamp);
      // Should contain hour and minute
      expect(formatted).toMatch(/\d{1,2}:\d{2}/);
    });
  });

  describe('generateId', () => {
    it('generates unique IDs', () => {
      const id1 = generateId();
      const id2 = generateId();
      expect(id1).not.toBe(id2);
    });

    it('generates ID with timestamp and random parts', () => {
      const id = generateId();
      expect(id).toMatch(/^\d+-[a-z0-9]+$/);
    });
  });
});

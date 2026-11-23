export function sanitizeDisplayName(name: string): string {
  return name.trim().slice(0, 64);
}

export function validateDisplayName(name: string): { valid: boolean; error?: string } {
  const sanitized = sanitizeDisplayName(name);
  if (!sanitized) {
    return { valid: false, error: 'Display name is required' };
  }
  if (sanitized.length > 64) {
    return { valid: false, error: 'Display name must be 64 characters or less' };
  }
  return { valid: true };
}

export function validateChatMessage(message: string): { valid: boolean; error?: string } {
  const trimmed = message.trim();
  if (!trimmed) {
    return { valid: false, error: 'Message cannot be empty' };
  }
  if (trimmed.length > 1000) {
    return { valid: false, error: 'Message must be 1000 characters or less' };
  }
  return { valid: true };
}

export function escapeHtml(text: string): string {
  const div = document.createElement('div');
  div.textContent = text;
  return div.innerHTML;
}

export function formatTimestamp(timestamp: number): string {
  const date = new Date(timestamp);
  return date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
}

export function generateId(): string {
  return `${Date.now()}-${Math.random().toString(36).slice(2, 9)}`;
}
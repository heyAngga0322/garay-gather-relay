const STORAGE_KEYS = {
  DISPLAY_NAME: 'meeting-display-name',
  HOST_TICKET_PREFIX: 'host-ticket:',
} as const;

export function getDisplayName(): string | null {
  try {
    return localStorage.getItem(STORAGE_KEYS.DISPLAY_NAME);
  } catch {
    return null;
  }
}

export function setDisplayName(name: string): void {
  try {
    localStorage.setItem(STORAGE_KEYS.DISPLAY_NAME, name.trim());
  } catch {
    // Ignore storage errors (private browsing, etc.)
  }
}

export function getHostTicket(roomId: string): string | null {
  try {
    return sessionStorage.getItem(`${STORAGE_KEYS.HOST_TICKET_PREFIX}${roomId}`);
  } catch {
    return null;
  }
}

export function setHostTicket(roomId: string, ticket: string): void {
  try {
    sessionStorage.setItem(`${STORAGE_KEYS.HOST_TICKET_PREFIX}${roomId}`, ticket);
  } catch {
    // Ignore storage errors
  }
}

export function clearHostTicket(roomId: string): void {
  try {
    sessionStorage.removeItem(`${STORAGE_KEYS.HOST_TICKET_PREFIX}${roomId}`);
  } catch {
    // Ignore storage errors
  }
}

export function parseRoomFromInput(value: string): string {
  const trimmed = value.trim();
  if (!trimmed) return '';
  try {
    const url = new URL(trimmed);
    return url.searchParams.get('room') || url.pathname.split('/').filter(Boolean).pop() || '';
  } catch {
    return trimmed;
  }
}

export function copyToClipboard(text: string): Promise<void> {
  if (navigator.clipboard && navigator.clipboard.writeText) {
    return navigator.clipboard.writeText(text);
  }
  // Fallback for older browsers
  return new Promise((resolve, reject) => {
    const field = document.createElement('input');
    field.value = text;
    document.body.appendChild(field);
    field.select();
    try {
      document.execCommand('copy');
      resolve();
    } catch (error) {
      reject(error);
    } finally {
      field.remove();
    }
  });
}
import type { CreateMeetingResponse, JoinTicketResponse, IceConfigResponse } from '../types';

const API_BASE = import.meta.env.VITE_API_BASE || '';

async function requestJson<T>(url: string, payload: object): Promise<T> {
  const response = await fetch(`${API_BASE}${url}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });

  const data = await response.json();
  if (!response.ok) {
    throw new Error(data.error || 'Request failed');
  }
  return data as T;
}

export async function createMeeting(displayName: string): Promise<CreateMeetingResponse> {
  return requestJson<CreateMeetingResponse>('/api/meeting', { display_name: displayName });
}

export async function getJoinTicket(roomId: string, displayName: string): Promise<JoinTicketResponse> {
  return requestJson<JoinTicketResponse>(`/api/meeting/${encodeURIComponent(roomId)}/ticket`, { display_name: displayName });
}

export async function getIceConfig(): Promise<IceConfigResponse> {
  const response = await fetch(`${API_BASE}/api/ice-config`);
  if (!response.ok) {
    throw new Error('Failed to fetch ICE config');
  }
  return response.json() as Promise<IceConfigResponse>;
}

export function buildWsUrl(roomId: string, ticket: string, displayName: string): string {
  const scheme = location.protocol === 'https:' ? 'wss:' : 'ws:';
  return `${scheme}//${location.host}/ws?room=${encodeURIComponent(roomId)}&ticket=${encodeURIComponent(ticket)}&display_name=${encodeURIComponent(displayName)}`;
}

export function buildInviteUrl(roomId: string): string {
  return `${location.origin}/?room=${encodeURIComponent(roomId)}`;
}
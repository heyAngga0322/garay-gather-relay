import type { ParticipantState, ChatMessage } from './signaling';

export type UserRole = 'host' | 'guest';
export type LayoutMode = 'grid' | 'speaker';
export type ConnectionStatus = 'connecting' | 'connected' | 'disconnected' | 'reconnecting' | 'failed';

export interface MeetingConfig {
  roomId: string;
  ticket: string;
  displayName: string;
  peerId?: string;
  role?: UserRole;
}

export interface MeetingState {
  roomId: string;
  peerId: string;
  role: UserRole;
  displayName: string;
  participants: Map<string, ParticipantState>;
  chatMessages: ChatMessage[];
  layout: LayoutMode;
  pinnedPeerId: string;
  activeSpeakerId: string;
  connectionStatus: ConnectionStatus;
  isChatOpen: boolean;
  unreadChatCount: number;
  hasScrolledUp: boolean;
  reconnectAttempts: number;
  isReconnecting: boolean;
  isLeaving: boolean;
  peerRebuildInProgress: boolean;
}

export interface EntryFormData {
  displayName: string;
  roomInput: string;
}

export interface EntryError {
  message: string;
  isError: boolean;
}

export interface MeetingError {
  message: string;
  isError: boolean;
}
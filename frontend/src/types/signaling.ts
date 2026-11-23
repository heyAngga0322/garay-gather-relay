export type SignalKind =
  | 'welcome' | 'roster' | 'peer-joined' | 'peer-left'
  | 'offer' | 'answer' | 'candidate'
  | 'state' | 'participant-state'
  | 'chat' | 'chat-message'
  | 'relay-error' | 'error';

export interface CandidateMessage {
  candidate: string;
  sdpMid?: string;
  sdpMLineIndex?: number;
}

export interface ParticipantState {
  peer_id: string;
  display_name: string;
  role: 'host' | 'guest';
  muted: boolean;
  camera_on: boolean;
  screen_share: boolean;
  admitted: boolean;
  connected: boolean;
}

export interface SignalMessage {
  type: SignalKind;
  room: string;
  peer_id: string;
  from: string;
  to: string;
  display_name: string;
  role: string;
  muted: boolean;
  camera_on: boolean;
  screen_share: boolean;
  sdp: string;
  candidate?: CandidateMessage;
  participants: ParticipantState[];
  chat_message: string;
  chat_timestamp: number;
  chat_sender: string;
  chat_sender_role: string;
}

export interface RoomQuery {
  room?: string;
  ticket?: string;
  display_name?: string;
}

export interface ChatMessage {
  id: string;
  sender_id: string;
  sender_name: string;
  sender_role: string;
  content: string;
  timestamp: number;
}

export interface CreateMeetingRequest {
  display_name: string;
}

export interface CreateMeetingResponse {
  room_id: string;
  invite_url: string;
  host_ticket: string;
}

export interface JoinTicketRequest {
  display_name: string;
}

export interface JoinTicketResponse {
  ticket: string;
}

export interface IceConfigResponse {
  iceServers: RTCIceServer[];
}
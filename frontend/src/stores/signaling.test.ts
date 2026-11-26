import { describe, it, expect, vi, beforeEach } from 'vitest';
import { setActivePinia, createPinia } from 'pinia';
import { useSignalingStore } from './signaling';
import type { SignalMessage, ParticipantState } from '../types';

describe('Signaling Store', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
  });

  it('initializes with correct default state', () => {
    const store = useSignalingStore();
    expect(store.status).toBe('closed');
    expect(store.peerId).toBe('');
    expect(store.role).toBe('guest');
    expect(store.roomId).toBe('');
    expect(store.displayName).toBe('');
    expect(store.participants.size).toBe(0);
  });

  it('connect sets status to connecting', () => {
    const store = useSignalingStore();
    store.connect('ws://localhost:3000/ws?room=test&ticket=123');
    expect(store.status).toBe('connecting');
  });

  it('send sends message when socket is open', () => {
    const store = useSignalingStore();
    const mockWs = { readyState: WebSocket.OPEN, send: vi.fn() };
    store.ws = mockWs as any;
    store.send({ type: 'test' });
    expect(mockWs.send).toHaveBeenCalledWith('{"type":"test"}');
  });

  it('send does not send when socket is not open', () => {
    const store = useSignalingStore();
    const mockWs = { readyState: WebSocket.CLOSED, send: vi.fn() };
    store.ws = mockWs as any;
    store.send({ type: 'test' });
    expect(mockWs.send).not.toHaveBeenCalled();
  });

  it('on registers handler and returns unsubscribe', () => {
    const store = useSignalingStore();
    const handler = vi.fn();
    const unsubscribe = store.on('welcome', handler);
    expect(typeof unsubscribe).toBe('function');
    unsubscribe();
    // handlers is internal state, verify behavior by calling off
    store.off('welcome', handler);
    // No error should be thrown
  });

  it('setParticipants updates participants map', () => {
    const store = useSignalingStore();
    const participants: ParticipantState[] = [
      { peer_id: 'peer-1', display_name: 'User 1', role: 'guest', muted: false, camera_on: true, screen_share: false, admitted: true, connected: true },
    ];
    store.setParticipants(participants);
    expect(store.participants.size).toBe(1);
    expect(store.participants.get('peer-1')?.display_name).toBe('User 1');
  });

  it('addOrUpdateParticipant adds new participant', () => {
    const store = useSignalingStore();
    const participant: ParticipantState = {
      peer_id: 'peer-2',
      display_name: 'User 2',
      role: 'guest',
      muted: false,
      camera_on: true,
      screen_share: false,
      admitted: true,
      connected: true,
    };
    store.addOrUpdateParticipant(participant);
    expect(store.participants.size).toBe(1);
    expect(store.participants.get('peer-2')?.display_name).toBe('User 2');
  });

  it('removeParticipant removes participant', () => {
    const store = useSignalingStore();
    const participant: ParticipantState = {
      peer_id: 'peer-3',
      display_name: 'User 3',
      role: 'guest',
      muted: false,
      camera_on: true,
      screen_share: false,
      admitted: true,
      connected: true,
    };
    store.addOrUpdateParticipant(participant);
    store.removeParticipant('peer-3');
    expect(store.participants.size).toBe(0);
  });

  it('updateLocalState updates local participant', () => {
    const store = useSignalingStore();
    store.peerId = 'local-peer';
    store.addOrUpdateParticipant({
      peer_id: 'local-peer',
      display_name: 'Local User',
      role: 'guest',
      muted: false,
      camera_on: true,
      screen_share: false,
      admitted: true,
      connected: true,
    });
    store.updateLocalState({ muted: true, camera_on: false });
    expect(store.participants.get('local-peer')?.muted).toBe(true);
    expect(store.participants.get('local-peer')?.camera_on).toBe(false);
  });

  it('resetForReconnect clears participants and peerId', () => {
    const store = useSignalingStore();
    store.peerId = 'test-peer';
    store.role = 'host';
    store.addOrUpdateParticipant({
      peer_id: 'test-peer',
      display_name: 'Test',
      role: 'host',
      muted: false,
      camera_on: true,
      screen_share: false,
      admitted: true,
      connected: true,
    });
    store.resetForReconnect();
    expect(store.peerId).toBe('');
    expect(store.role).toBe('guest');
    expect(store.participants.size).toBe(0);
  });

  it('reset clears all state', () => {
    const store = useSignalingStore();
    store.peerId = 'test-peer';
    store.role = 'host';
    store.roomId = 'test-room';
    store.displayName = 'Test User';
    store.addOrUpdateParticipant({
      peer_id: 'test-peer',
      display_name: 'Test',
      role: 'host',
      muted: false,
      camera_on: true,
      screen_share: false,
      admitted: true,
      connected: true,
    });
    store.reset();
    expect(store.peerId).toBe('');
    expect(store.role).toBe('guest');
    expect(store.roomId).toBe('');
    expect(store.displayName).toBe('');
    expect(store.participants.size).toBe(0);
    // handlers is internal state, not exposed
  });

  it('computed participantList returns array of participants', () => {
    const store = useSignalingStore();
    store.addOrUpdateParticipant({
      peer_id: 'peer-1',
      display_name: 'User 1',
      role: 'guest',
      muted: false,
      camera_on: true,
      screen_share: false,
      admitted: true,
      connected: true,
    });
    expect(store.participantList.length).toBe(1);
  });

  it('computed connectedParticipants filters connected participants', () => {
    const store = useSignalingStore();
    store.addOrUpdateParticipant({
      peer_id: 'peer-1',
      display_name: 'User 1',
      role: 'guest',
      muted: false,
      camera_on: true,
      screen_share: false,
      admitted: true,
      connected: true,
    });
    store.addOrUpdateParticipant({
      peer_id: 'peer-2',
      display_name: 'User 2',
      role: 'guest',
      muted: false,
      camera_on: true,
      screen_share: false,
      admitted: true,
      connected: false,
    });
    expect(store.connectedParticipants.length).toBe(1);
    expect(store.connectedParticipants[0].peer_id).toBe('peer-1');
  });

  it('computed otherParticipants excludes local peer', () => {
    const store = useSignalingStore();
    store.peerId = 'local-peer';
    store.addOrUpdateParticipant({
      peer_id: 'local-peer',
      display_name: 'Local',
      role: 'guest',
      muted: false,
      camera_on: true,
      screen_share: false,
      admitted: true,
      connected: true,
    });
    store.addOrUpdateParticipant({
      peer_id: 'remote-peer',
      display_name: 'Remote',
      role: 'guest',
      muted: false,
      camera_on: true,
      screen_share: false,
      admitted: true,
      connected: true,
    });
    expect(store.otherParticipants.length).toBe(1);
    expect(store.otherParticipants[0].peer_id).toBe('remote-peer');
  });

  it('computed host finds host participant', () => {
    const store = useSignalingStore();
    store.addOrUpdateParticipant({
      peer_id: 'peer-1',
      display_name: 'User 1',
      role: 'guest',
      muted: false,
      camera_on: true,
      screen_share: false,
      admitted: true,
      connected: true,
    });
    store.addOrUpdateParticipant({
      peer_id: 'peer-2',
      display_name: 'Host',
      role: 'host',
      muted: false,
      camera_on: true,
      screen_share: false,
      admitted: true,
      connected: true,
    });
    expect(store.host?.peer_id).toBe('peer-2');
    expect(store.host?.role).toBe('host');
  });
});
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { setActivePinia, createPinia } from 'pinia';
import { useMeetingStore } from './meeting';

describe('Meeting Store', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
  });

  it('initializes with correct default state', () => {
    const store = useMeetingStore();
    expect(store.roomId).toBe('');
    expect(store.ticket).toBe('');
    expect(store.peerId).toBe('');
    expect(store.role).toBe('guest');
    expect(store.displayName).toBe('');
    expect(store.layout).toBe('grid');
    expect(store.pinnedPeerId).toBe('');
    expect(store.isChatOpen).toBe(false);
    expect(store.unreadChatCount).toBe(0);
    expect(store.hasScrolledUp).toBe(false);
    expect(store.connectionStatus).toBe('connecting');
    expect(store.reconnectAttempts).toBe(0);
    expect(store.isReconnecting).toBe(false);
    expect(store.isLeaving).toBe(false);
    expect(store.peerRebuildInProgress).toBe(false);
    expect(store.chatMessages.length).toBe(0);
    expect(store.entryError).toBe('');
    expect(store.meetingError).toBe('');
    expect(store.entryForm).toEqual({ displayName: '', roomInput: '' });
  });

  it('setConfig sets meeting configuration', () => {
    const store = useMeetingStore();
    store.setConfig({
      roomId: 'test-room',
      ticket: 'test-ticket',
      displayName: 'Test User',
      peerId: 'peer-123',
      role: 'host',
    });
    expect(store.roomId).toBe('test-room');
    expect(store.ticket).toBe('test-ticket');
    expect(store.displayName).toBe('Test User');
    expect(store.peerId).toBe('peer-123');
    expect(store.role).toBe('host');
  });

  it('setPeerId updates peerId', () => {
    const store = useMeetingStore();
    store.setPeerId('new-peer-id');
    expect(store.peerId).toBe('new-peer-id');
  });

  it('setRole updates role', () => {
    const store = useMeetingStore();
    store.setRole('host');
    expect(store.role).toBe('host');
  });

  it('setLayout updates layout', () => {
    const store = useMeetingStore();
    store.setLayout('speaker');
    expect(store.layout).toBe('speaker');
  });

  it('togglePin pins and unpins peer', () => {
    const store = useMeetingStore();
    store.togglePin('peer-1');
    expect(store.pinnedPeerId).toBe('peer-1');
    store.togglePin('peer-1');
    expect(store.pinnedPeerId).toBe('');
  });

  it('setConnectionStatus updates connection status', () => {
    const store = useMeetingStore();
    store.setConnectionStatus('connected');
    expect(store.connectionStatus).toBe('connected');
  });

  it('incrementReconnectAttempts increments counter', () => {
    const store = useMeetingStore();
    store.incrementReconnectAttempts();
    store.incrementReconnectAttempts();
    expect(store.reconnectAttempts).toBe(2);
  });

  it('resetReconnectAttempts resets counter', () => {
    const store = useMeetingStore();
    store.incrementReconnectAttempts();
    store.incrementReconnectAttempts();
    store.resetReconnectAttempts();
    expect(store.reconnectAttempts).toBe(0);
  });

  it('setReconnecting updates reconnecting state', () => {
    const store = useMeetingStore();
    store.setReconnecting(true);
    expect(store.isReconnecting).toBe(true);
    store.setReconnecting(false);
    expect(store.isReconnecting).toBe(false);
  });

  it('setLeaving updates leaving state', () => {
    const store = useMeetingStore();
    store.setLeaving(true);
    expect(store.isLeaving).toBe(true);
  });

  it('setPeerRebuildInProgress updates rebuild state', () => {
    const store = useMeetingStore();
    store.setPeerRebuildInProgress(true);
    expect(store.peerRebuildInProgress).toBe(true);
  });

  it('addChatMessage adds message and limits to 100', () => {
    const store = useMeetingStore();
    store.peerId = 'local-peer';
    for (let i = 0; i < 105; i++) {
      store.addChatMessage({
        id: `msg-${i}`,
        sender_id: 'sender',
        sender_name: 'Sender',
        sender_role: 'guest',
        content: `Message ${i}`,
        timestamp: Date.now(),
      });
    }
    expect(store.chatMessages.length).toBe(100);
    expect(store.chatMessages[0].content).toBe('Message 5');
  });

  it('addChatMessage increments unread count when chat closed and not own message', () => {
    const store = useMeetingStore();
    store.peerId = 'local-peer';
    store.isChatOpen = false;
    store.addChatMessage({
      id: 'msg-1',
      sender_id: 'other-peer',
      sender_name: 'Other',
      sender_role: 'guest',
      content: 'Hello',
      timestamp: Date.now(),
    });
    expect(store.unreadChatCount).toBe(1);
  });

  it('addChatMessage does not increment unread for own message', () => {
    const store = useMeetingStore();
    store.peerId = 'local-peer';
    store.isChatOpen = false;
    store.addChatMessage({
      id: 'msg-1',
      sender_id: 'local-peer',
      sender_name: 'Me',
      sender_role: 'guest',
      content: 'Hello',
      timestamp: Date.now(),
    });
    expect(store.unreadChatCount).toBe(0);
  });

  it('clearChatMessages clears messages and unread count', () => {
    const store = useMeetingStore();
    store.addChatMessage({
      id: 'msg-1',
      sender_id: 'other-peer',
      sender_name: 'Other',
      sender_role: 'guest',
      content: 'Hello',
      timestamp: Date.now(),
    });
    store.clearChatMessages();
    expect(store.chatMessages.length).toBe(0);
    expect(store.unreadChatCount).toBe(0);
    expect(store.hasScrolledUp).toBe(false);
  });

  it('setChatOpen opens and closes chat', () => {
    const store = useMeetingStore();
    store.setChatOpen(true);
    expect(store.isChatOpen).toBe(true);
    expect(store.unreadChatCount).toBe(0);
    expect(store.hasScrolledUp).toBe(false);

    store.unreadChatCount = 5;
    store.setChatOpen(false);
    expect(store.isChatOpen).toBe(false);
  });

  it('setHasScrolledUp updates scroll state', () => {
    const store = useMeetingStore();
    store.setHasScrolledUp(true);
    expect(store.hasScrolledUp).toBe(true);
  });

  it('markChatRead resets unread count', () => {
    const store = useMeetingStore();
    store.unreadChatCount = 10;
    store.markChatRead();
    expect(store.unreadChatCount).toBe(0);
  });

  it('setEntryError sets error message', () => {
    const store = useMeetingStore();
    store.setEntryError('Test error', true);
    expect(store.entryError).toBe('Test error');
    expect(store.entryErrorIsError).toBe(true);
  });

  it('clearEntryError clears error', () => {
    const store = useMeetingStore();
    store.setEntryError('Test error', true);
    store.clearEntryError();
    expect(store.entryError).toBe('');
    expect(store.entryErrorIsError).toBe(false);
  });

  it('setMeetingError sets meeting error', () => {
    const store = useMeetingStore();
    store.setMeetingError('Meeting error', true);
    expect(store.meetingError).toBe('Meeting error');
    expect(store.meetingErrorIsError).toBe(true);
  });

  it('clearMeetingError clears meeting error', () => {
    const store = useMeetingStore();
    store.setMeetingError('Meeting error', true);
    store.clearMeetingError();
    expect(store.meetingError).toBe('');
    expect(store.meetingErrorIsError).toBe(false);
  });

  it('setEntryForm updates form data', () => {
    const store = useMeetingStore();
    store.setEntryForm({ displayName: 'New Name' });
    expect(store.entryForm.displayName).toBe('New Name');
    expect(store.entryForm.roomInput).toBe('');
  });

  it('clearEntryForm resets form', () => {
    const store = useMeetingStore();
    store.setEntryForm({ displayName: 'Name', roomInput: 'Room' });
    store.clearEntryForm();
    expect(store.entryForm).toEqual({ displayName: '', roomInput: '' });
  });

  it('resetForReconnect resets reconnect-specific state', () => {
    const store = useMeetingStore();
    store.peerId = 'peer-1';
    store.role = 'host';
    store.layout = 'speaker';
    store.pinnedPeerId = 'peer-2';
    store.connectionStatus = 'connected';
    store.chatMessages = [{ id: '1', sender_id: 'peer-2', sender_name: 'User', sender_role: 'guest', content: 'Hi', timestamp: Date.now() }];
    store.resetForReconnect();
    expect(store.peerId).toBe('');
    expect(store.role).toBe('guest');
    expect(store.layout).toBe('grid');
    expect(store.pinnedPeerId).toBe('');
    expect(store.connectionStatus).toBe('reconnecting');
    expect(store.chatMessages.length).toBe(0);
  });

  it('reset clears all state', () => {
    const store = useMeetingStore();
    store.roomId = 'room';
    store.ticket = 'ticket';
    store.peerId = 'peer';
    store.role = 'host';
    store.displayName = 'Name';
    store.layout = 'speaker';
    store.pinnedPeerId = 'peer-2';
    store.isChatOpen = true;
    store.unreadChatCount = 5;
    store.hasScrolledUp = true;
    store.connectionStatus = 'connected';
    store.reconnectAttempts = 3;
    store.isReconnecting = true;
    store.isLeaving = true;
    store.peerRebuildInProgress = true;
    store.chatMessages = [{ id: '1', sender_id: 'peer', sender_name: 'User', sender_role: 'guest', content: 'Hi', timestamp: Date.now() }];
    store.entryError = 'Error';
    store.meetingError = 'Error';
    store.entryErrorIsError = true;
    store.meetingErrorIsError = true;
    store.entryForm = { displayName: 'Name', roomInput: 'Room' };
    store.reset();
    expect(store.roomId).toBe('');
    expect(store.ticket).toBe('');
    expect(store.peerId).toBe('');
    expect(store.role).toBe('guest');
    expect(store.displayName).toBe('');
    expect(store.layout).toBe('grid');
    expect(store.pinnedPeerId).toBe('');
    expect(store.isChatOpen).toBe(false);
    expect(store.unreadChatCount).toBe(0);
    expect(store.hasScrolledUp).toBe(false);
    expect(store.connectionStatus).toBe('connecting');
    expect(store.reconnectAttempts).toBe(0);
    expect(store.isReconnecting).toBe(false);
    expect(store.isLeaving).toBe(false);
    expect(store.peerRebuildInProgress).toBe(false);
    expect(store.chatMessages.length).toBe(0);
    expect(store.entryError).toBe('');
    expect(store.meetingError).toBe('');
    expect(store.entryErrorIsError).toBe(false);
    expect(store.meetingErrorIsError).toBe(false);
    expect(store.entryForm).toEqual({ displayName: '', roomInput: '' });
  });

  it('computed isHost returns true for host role', () => {
    const store = useMeetingStore();
    store.role = 'host';
    expect(store.isHost).toBe(true);
    store.role = 'guest';
    expect(store.isHost).toBe(false);
  });

  it('computed isConnected returns true for connected status', () => {
    const store = useMeetingStore();
    store.connectionStatus = 'connected';
    expect(store.isConnected).toBe(true);
    store.connectionStatus = 'connecting';
    expect(store.isConnected).toBe(false);
  });

  it('computed canReconnect returns true when attempts < 5 and not leaving', () => {
    const store = useMeetingStore();
    store.reconnectAttempts = 3;
    store.isLeaving = false;
    expect(store.canReconnect).toBe(true);
    store.reconnectAttempts = 5;
    expect(store.canReconnect).toBe(false);
    store.reconnectAttempts = 3;
    store.isLeaving = true;
    expect(store.canReconnect).toBe(false);
  });
});
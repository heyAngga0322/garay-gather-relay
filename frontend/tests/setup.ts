import { vi } from 'vitest';

// Mock MediaStream and related APIs
class MockMediaStream {
  tracks: MediaStreamTrack[] = [];
  getAudioTracks() { return this.tracks.filter(t => t.kind === 'audio'); }
  getVideoTracks() { return this.tracks.filter(t => t.kind === 'video'); }
  getTracks() { return this.tracks; }
  addTrack(track: MediaStreamTrack) { this.tracks.push(track); }
  removeTrack(track: MediaStreamTrack) { this.tracks = this.tracks.filter(t => t !== track); }
}

class MockMediaStreamTrack {
  kind: 'audio' | 'video';
  enabled = true;
  id = 'mock-track-id';

  constructor(kind: 'audio' | 'video') {
    this.kind = kind;
  }

  stop() { this.enabled = false; }
  addEventListener() {}
  removeEventListener() {}
}

// Make them available globally
vi.stubGlobal('MediaStream', MockMediaStream);
vi.stubGlobal('MediaStreamTrack', MockMediaStreamTrack);

// Mock WebSocket
// Use a symbol to store mock functions separately from the instance
const mockWebSocketSend = vi.fn();
const mockWebSocketClose = vi.fn((instance: MockWebSocket) => {
  instance.readyState = WebSocket.CLOSED;
  instance.onclose?.(new CloseEvent('close'));
});

// Make MockWebSocket extend EventTarget like real WebSocket
// This prevents Vue from making it reactive
class MockWebSocket extends EventTarget {
  readyState = WebSocket.CONNECTING;
  onopen: ((event: Event) => void) | null = null;
  onclose: ((event: CloseEvent) => void) | null = null;
  onmessage: ((event: MessageEvent) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;

  // Use regular functions that delegate to mock functions
  send = (data: string) => mockWebSocketSend(data);
  close = () => mockWebSocketClose(this);

  constructor(public url: string) {
    super();
    // Store instance globally for tests to access
    (globalThis as any).__mockWebSocketInstance = this;
    // Don't auto-open - tests will manually trigger open via triggerOpen()
    this.readyState = WebSocket.CONNECTING;
  }

  // Test helper to manually trigger open event
  triggerOpen(): void {
    this.readyState = WebSocket.OPEN;
    console.log('[MockWebSocket] triggerOpen called, onopen:', this.onopen ? 'set' : 'not set');
    const event = new Event('open');
    console.log('[MockWebSocket] calling onopen with event:', event);
    console.log('[MockWebSocket] this in triggerOpen:', this);
    const result = this.onopen?.(event);
    console.log('[MockWebSocket] onopen returned:', result);
  }

  addEventListener(type: string, handler: EventListener) {
    console.log('[MockWebSocket] addEventListener called for:', type);
    super.addEventListener(type, handler);
    if (type === 'open') this.onopen = handler as (event: Event) => void;
    else if (type === 'close') this.onclose = handler as (event: CloseEvent) => void;
    else if (type === 'message') this.onmessage = handler as (event: MessageEvent) => void;
    else if (type === 'error') this.onerror = handler as (event: Event) => void;
  }

  removeEventListener(type: string, handler: EventListener) {
    super.removeEventListener(type, handler);
    if (type === 'open' && this.onopen === handler) this.onopen = null;
    else if (type === 'close' && this.onclose === handler) this.onclose = null;
    else if (type === 'message' && this.onmessage === handler) this.onmessage = null;
    else if (type === 'error' && this.onerror === handler) this.onerror = null;
  }

  static CONNECTING = 0;
  static OPEN = 1;
  static CLOSING = 2;
  static CLOSED = 3;
}

// Export mock functions for tests to use
(globalThis as any).__mockWebSocketSend = mockWebSocketSend;
(globalThis as any).__mockWebSocketClose = mockWebSocketClose;

vi.stubGlobal('WebSocket', MockWebSocket);
vi.stubGlobal('MediaStream', MockMediaStream);
vi.stubGlobal('MediaStreamTrack', MockMediaStreamTrack);

// Mock RTCPeerConnection
class MockRTCPeerConnection {
  connectionState: RTCPeerConnectionState = 'new';
  signalingState: SignalingState = 'stable';
  iceConnectionState: RTCIceConnectionState = 'new';

  onicecandidate: ((event: RTCPeerConnectionIceEvent) => void) | null = null;
  onconnectionstatechange: (() => void) | null = null;
  ontrack: ((event: RTCTrackEvent) => void) | null = null;

  localDescription: RTCSessionDescription | null = null;
  remoteDescription: RTCSessionDescription | null = null;

  senders: RTCRtpSender[] = [];
  receivers: RTCRtpReceiver[] = [];

  constructor() {}

  addTrack() {
    return { track: null, replaceTrack: vi.fn() };
  }

  createOffer() {
    return Promise.resolve({ type: 'offer', sdp: 'mock-sdp' });
  }

  createAnswer() {
    return Promise.resolve({ type: 'answer', sdp: 'mock-sdp' });
  }

  setLocalDescription(desc: RTCSessionDescriptionInit) {
    this.localDescription = desc as RTCSessionDescription;
    return Promise.resolve();
  }

  setRemoteDescription(desc: RTCSessionDescriptionInit) {
    this.remoteDescription = desc as RTCSessionDescription;
    return Promise.resolve();
  }

  addIceCandidate() {
    return Promise.resolve();
  }

  getSenders() { return this.senders; }
  getReceivers() { return this.receivers; }

  close() {
    this.connectionState = 'closed';
  }

  addEventListener(type: string, handler: EventListener) {}
  removeEventListener(type: string, handler: EventListener) {}
}

vi.stubGlobal('RTCPeerConnection', MockRTCPeerConnection);

// Mock navigator.mediaDevices
Object.defineProperty(navigator, 'mediaDevices', {
  value: {
    enumerateDevices: vi.fn().mockResolvedValue([
      { deviceId: 'audio-1', kind: 'audioinput', label: 'Microphone 1', groupId: 'group-1' },
      { deviceId: 'video-1', kind: 'videoinput', label: 'Camera 1', groupId: 'group-1' },
    ]),
    getUserMedia: vi.fn().mockResolvedValue(new MockMediaStream()),
    getDisplayMedia: vi.fn().mockResolvedValue(new MockMediaStream()),
  },
  configurable: true,
});

// Mock AudioContext
class MockAudioContext {
  state = 'running';
  createMediaStreamSource() { return { connect: vi.fn(), disconnect: vi.fn() }; }
  createAnalyser() { return { fftSize: 512, connect: vi.fn(), disconnect: vi.fn(), getByteTimeDomainData: vi.fn() }; }
  resume() { return Promise.resolve(); }
  close() { return Promise.resolve(); }
}

vi.stubGlobal('AudioContext', MockAudioContext);

// Mock requestAnimationFrame/cancelAnimationFrame
vi.stubGlobal('requestAnimationFrame', (cb: FrameRequestCallback) => setTimeout(cb, 16));
vi.stubGlobal('cancelAnimationFrame', (id: number) => clearTimeout(id));

// Mock localStorage/sessionStorage
const storageMock = () => {
  let store: Record<string, string> = {};
  return {
    getItem: (key: string) => store[key] || null,
    setItem: (key: string, value: string) => { store[key] = value; },
    removeItem: (key: string) => { delete store[key]; },
    clear: () => { store = {}; },
  };
};

vi.stubGlobal('localStorage', storageMock());
vi.stubGlobal('sessionStorage', storageMock());

// Mock clipboard
vi.stubGlobal('navigator', {
  ...navigator,
  clipboard: {
    writeText: vi.fn().mockResolvedValue(undefined),
    readText: vi.fn().mockResolvedValue(''),
  },
  permissions: {
    query: vi.fn().mockResolvedValue({ state: 'granted' }),
  },
});
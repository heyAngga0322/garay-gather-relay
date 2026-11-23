import { ref, onUnmounted, type Ref } from 'vue';
// RTCIceServer is a built-in DOM type

export interface UseWebRTCReturn {
  peerConnection: Ref<RTCPeerConnection | null>;
  localStream: Ref<MediaStream | null>;
  remoteStreams: Ref<Map<string, MediaStream>>;
  iceServers: Ref<RTCIceServer[]>;
  createPeerConnection: (iceServers: RTCIceServer[], localStream: MediaStream) => RTCPeerConnection;
  closePeerConnection: () => void;
  createOffer: () => Promise<RTCSessionDescriptionInit | null>;
  createAnswer: () => Promise<RTCSessionDescriptionInit | null>;
  setLocalDescription: (desc: RTCSessionDescriptionInit) => Promise<void>;
  setRemoteDescription: (desc: RTCSessionDescriptionInit) => Promise<void>;
  addIceCandidate: (candidate: RTCIceCandidateInit) => Promise<void>;
  replaceVideoTrack: (track: MediaStreamTrack | null) => Promise<void>;
  getConnectionState: () => RTCPeerConnectionState;
  onConnectionStateChange: (handler: (state: RTCPeerConnectionState) => void) => () => void;
  onTrack: (handler: (event: RTCTrackEvent, peerId: string) => void) => () => void;
  onIceCandidate: (handler: (candidate: RTCIceCandidate | null) => void) => () => void;
}

export function useWebRTC(): UseWebRTCReturn {
  const peerConnection = ref<RTCPeerConnection | null>(null);
  const localStream = ref<MediaStream | null>(null);
  const remoteStreams = ref<Map<string, MediaStream>>(new Map());
  const iceServers = ref<RTCIceServer[]>([{ urls: ['stun:stun.l.google.com:19302'] }]);

  const connectionStateHandlers = ref<Set<(state: RTCPeerConnectionState) => void>>(new Set());
  const trackHandlers = ref<Set<(event: RTCTrackEvent, peerId: string) => void>>(new Set());
  const iceCandidateHandlers = ref<Set<(candidate: RTCIceCandidate | null) => void>>(new Set());

  function createPeerConnection(servers: RTCIceServer[], stream: MediaStream): RTCPeerConnection {
    if (peerConnection.value) {
      closePeerConnection();
    }

    iceServers.value = servers;
    localStream.value = stream;

    const pc = new RTCPeerConnection({ iceServers: servers });
    peerConnection.value = pc;

    // Add local tracks
    for (const track of stream.getTracks()) {
      pc.addTrack(track, stream);
    }

    // ICE candidate handler
    pc.addEventListener('icecandidate', (event) => {
      for (const handler of iceCandidateHandlers.value) {
        try { handler(event.candidate); } catch (e) { console.error('[WebRTC] ICE handler error:', e); }
      }
    });

    // Connection state handler
    pc.addEventListener('connectionstatechange', () => {
      const state = pc.connectionState;
      for (const handler of connectionStateHandlers.value) {
        try { handler(state); } catch (e) { console.error('[WebRTC] Connection state handler error:', e); }
      }
    });

    // Track handler
    pc.addEventListener('track', (event) => {
      const streams = event.streams;
      if (streams.length === 0) return;

      const stream = streams[0];
      // Extract peerId from stream ID (format: relay-{room}-{peerId})
      const prefix = 'relay-';
      const streamId = stream.id;
      let peerId = '';

      if (streamId.startsWith(prefix)) {
        const parts = streamId.slice(prefix.length).split('-');
        if (parts.length >= 2) {
          peerId = parts.slice(1).join('-');
        }
      }

      if (!peerId) {
        console.warn('[WebRTC] Received track without participant identity');
        return;
      }

      // Store remote stream
      let remoteStream = remoteStreams.value.get(peerId);
      if (!remoteStream) {
        remoteStream = new MediaStream();
        remoteStreams.value.set(peerId, remoteStream);
      }

      // Add track to remote stream
      if (!remoteStream.getTracks().some(t => t.id === event.track.id)) {
        remoteStream.addTrack(event.track);
      }

      for (const handler of trackHandlers.value) {
        try { handler(event, peerId); } catch (e) { console.error('[WebRTC] Track handler error:', e); }
      }
    });

    return pc;
  }

  function closePeerConnection() {
    if (peerConnection.value) {
      peerConnection.value.close();
      peerConnection.value = null;
    }
    remoteStreams.value.clear();
    localStream.value = null;
  }

  async function createOffer(): Promise<RTCSessionDescriptionInit | null> {
    if (!peerConnection.value) return null;
    try {
      const offer = await peerConnection.value.createOffer();
      return offer;
    } catch (error) {
      console.error('[WebRTC] Create offer failed:', error);
      return null;
    }
  }

  async function createAnswer(): Promise<RTCSessionDescriptionInit | null> {
    if (!peerConnection.value) return null;
    try {
      const answer = await peerConnection.value.createAnswer();
      return answer;
    } catch (error) {
      console.error('[WebRTC] Create answer failed:', error);
      return null;
    }
  }

  async function setLocalDescription(desc: RTCSessionDescriptionInit): Promise<void> {
    if (!peerConnection.value) return;
    try {
      await peerConnection.value.setLocalDescription(desc);
    } catch (error) {
      console.error('[WebRTC] Set local description failed:', error);
      throw error;
    }
  }

  async function setRemoteDescription(desc: RTCSessionDescriptionInit): Promise<void> {
    if (!peerConnection.value) return;
    try {
      await peerConnection.value.setRemoteDescription(desc);
    } catch (error) {
      console.error('[WebRTC] Set remote description failed:', error);
      throw error;
    }
  }

  async function addIceCandidate(candidate: RTCIceCandidateInit): Promise<void> {
    if (!peerConnection.value) return;
    try {
      await peerConnection.value.addIceCandidate(candidate);
    } catch (error) {
      console.error('[WebRTC] Add ICE candidate failed:', error);
    }
  }

  async function replaceVideoTrack(track: MediaStreamTrack | null): Promise<void> {
    if (!peerConnection.value) return;
    try {
      const sender = peerConnection.value.getSenders().find(s => s.track?.kind === 'video');
      if (sender) {
        await sender.replaceTrack(track);
      }
    } catch (error) {
      console.error('[WebRTC] Replace video track failed:', error);
    }
  }

  function getConnectionState(): RTCPeerConnectionState {
    return peerConnection.value?.connectionState ?? 'new';
  }

  function onConnectionStateChange(handler: (state: RTCPeerConnectionState) => void) {
    connectionStateHandlers.value.add(handler);
    return () => connectionStateHandlers.value.delete(handler);
  }

  function onTrack(handler: (event: RTCTrackEvent, peerId: string) => void) {
    trackHandlers.value.add(handler);
    return () => trackHandlers.value.delete(handler);
  }

  function onIceCandidate(handler: (candidate: RTCIceCandidate | null) => void) {
    iceCandidateHandlers.value.add(handler);
    return () => iceCandidateHandlers.value.delete(handler);
  }

  onUnmounted(() => {
    closePeerConnection();
  });

  return {
    peerConnection,
    localStream,
    remoteStreams,
    iceServers,
    createPeerConnection,
    closePeerConnection,
    createOffer,
    createAnswer,
    setLocalDescription,
    setRemoteDescription,
    addIceCandidate,
    replaceVideoTrack,
    getConnectionState,
    onConnectionStateChange,
    onTrack,
    onIceCandidate,
  };
}
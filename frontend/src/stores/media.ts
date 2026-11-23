import { defineStore } from 'pinia';
import { ref, computed } from 'vue';
import type { MediaDevice, RemoteMediaState } from '../types';

export const useMediaStore = defineStore('media', () => {
  // Local media
  const localStream = ref<MediaStream | null>(null);
  const audioTrack = ref<MediaStreamTrack | null>(null);
  const videoTrack = ref<MediaStreamTrack | null>(null);
  const screenShareStream = ref<MediaStream | null>(null);
  const screenShareActive = ref(false);
  const microphoneDeviceId = ref<string>('');
  const cameraDeviceId = ref<string>('');

  // Remote media
  const remoteMedia = ref<Map<string, RemoteMediaState>>(new Map());

  // Speaker detection
  const audioContext = ref<AudioContext | null>(null);
  const speakerLevels = ref<Map<string, number>>(new Map());
  const activeSpeakerId = ref<string>('');
  const speakerFrame = ref<number>(0);

  // Available devices
  const audioDevices = ref<MediaDevice[]>([]);
  const videoDevices = ref<MediaDevice[]>([]);
  const devicesLoaded = ref(false);

  // Computed
  const hasAudio = computed(() => audioTrack.value !== null);
  const hasVideo = computed(() => videoTrack.value !== null);
  const audioEnabled = computed(() => audioTrack.value?.enabled ?? false);
  const videoEnabled = computed(() => videoTrack.value?.enabled ?? false);
  const remoteStreams = computed(() => Array.from(remoteMedia.value.entries()));
  const remoteStreamMap = computed(() => {
    const map = new Map<string, MediaStream>();
    for (const [peerId, remote] of remoteMedia.value) {
      map.set(peerId, remote.stream);
    }
    return map;
  });

  // Local media controls
  function setLocalStream(stream: MediaStream) {
    localStream.value = stream;
    audioTrack.value = stream.getAudioTracks()[0] || null;
    videoTrack.value = stream.getVideoTracks()[0] || null;
  }

  function setAudioTrack(track: MediaStreamTrack | null) {
    audioTrack.value = track;
    if (track && localStream.value) {
      // Replace audio track in stream
      const oldTracks = localStream.value.getAudioTracks();
      for (const old of oldTracks) {
        localStream.value.removeTrack(old);
        old.stop();
      }
      localStream.value.addTrack(track);
    }
  }

  function setVideoTrack(track: MediaStreamTrack | null) {
    videoTrack.value = track;
    if (track && localStream.value) {
      const oldTracks = localStream.value.getVideoTracks();
      for (const old of oldTracks) {
        localStream.value.removeTrack(old);
        old.stop();
      }
      localStream.value.addTrack(track);
    }
  }

  function toggleAudio() {
    if (audioTrack.value) {
      audioTrack.value.enabled = !audioTrack.value.enabled;
    }
  }

  function toggleVideo() {
    if (videoTrack.value) {
      videoTrack.value.enabled = !videoTrack.value.enabled;
    }
  }

  function setMicrophoneDeviceId(id: string) {
    microphoneDeviceId.value = id;
  }

  function setCameraDeviceId(id: string) {
    cameraDeviceId.value = id;
  }

  // Screen share
  function setScreenShareStream(stream: MediaStream | null) {
    screenShareStream.value = stream;
    screenShareActive.value = stream !== null;
  }

  function stopScreenShare() {
    if (screenShareStream.value) {
      for (const track of screenShareStream.value.getTracks()) {
        track.stop();
      }
      screenShareStream.value = null;
    }
    screenShareActive.value = false;
  }

  // Remote media
  function addRemoteStream(peerId: string, stream: MediaStream) {
    const existing = remoteMedia.value.get(peerId);
    if (existing) {
      // Add new tracks to existing stream
      for (const track of stream.getTracks()) {
        if (!existing.stream.getTracks().some(t => t.id === track.id)) {
          existing.stream.addTrack(track);
        }
      }
    } else {
      remoteMedia.value.set(peerId, {
        stream,
        source: null,
        analyser: null,
        level: 0,
      });
    }
  }

  function removeRemoteStream(peerId: string) {
    const remote = remoteMedia.value.get(peerId);
    if (remote) {
      for (const track of remote.stream.getTracks()) {
        track.stop();
      }
      remote.source?.disconnect();
      remote.analyser?.disconnect();
      remoteMedia.value.delete(peerId);
    }
    speakerLevels.value.delete(peerId);
  }

  function clearRemoteStreams() {
    for (const [peerId] of remoteMedia.value) {
      removeRemoteStream(peerId);
    }
  }

  // Speaker detection
  async function initAudioContext() {
    if (!audioContext.value) {
      audioContext.value = new AudioContext();
    }
    if (audioContext.value.state === 'suspended') {
      await audioContext.value.resume();
    }
  }

  function setupSpeakerDetection(peerId: string, stream: MediaStream) {
    const remote = remoteMedia.value.get(peerId);
    if (!remote) return;

    initAudioContext().then(() => {
      if (!audioContext.value) return;

      try {
        remote.source = audioContext.value!.createMediaStreamSource(stream);
        remote.analyser = audioContext.value!.createAnalyser();
        remote.analyser.fftSize = 512;
        remote.source.connect(remote.analyser);
        remoteMedia.value.set(peerId, remote);

        if (!speakerFrame.value) {
          speakerFrame.value = requestAnimationFrame(sampleSpeakerLevels);
        }
      } catch (error) {
        console.warn('[Media] Speaker detection setup failed:', error);
        activeSpeakerId.value = peerId;
      }
    });
  }

  function sampleSpeakerLevels() {
    let loudestPeer = '';
    let loudestLevel = 0;

    for (const [peerId, remote] of remoteMedia.value) {
      if (!remote.analyser) continue;

      const samples = new Uint8Array(remote.analyser.fftSize);
      remote.analyser.getByteTimeDomainData(samples);

      let sum = 0;
      for (const sample of samples) {
        const value = (sample - 128) / 128;
        sum += value * value;
      }
      const level = Math.sqrt(sum / samples.length);
      remote.level = level;
      speakerLevels.value.set(peerId, level);

      if (level > loudestLevel) {
        loudestLevel = level;
        loudestPeer = peerId;
      }
    }

    if (loudestLevel > 0.035) {
      activeSpeakerId.value = loudestPeer;
    }

    speakerFrame.value = requestAnimationFrame(sampleSpeakerLevels);
  }

  function stopSpeakerDetection() {
    if (speakerFrame.value) {
      cancelAnimationFrame(speakerFrame.value);
      speakerFrame.value = 0;
    }
    if (audioContext.value) {
      audioContext.value.close().catch(() => {});
      audioContext.value = null;
    }
    speakerLevels.value.clear();
    activeSpeakerId.value = '';
  }

  // Device enumeration
  async function enumerateDevices() {
    if (!navigator.mediaDevices?.enumerateDevices) return;

    try {
      const devices = await navigator.mediaDevices.enumerateDevices();
      audioDevices.value = devices
        .filter(d => d.kind === 'audioinput')
        .map(d => ({ deviceId: d.deviceId, label: d.label || `Microphone ${d.deviceId}`, kind: 'audioinput' }));
      videoDevices.value = devices
        .filter(d => d.kind === 'videoinput')
        .map(d => ({ deviceId: d.deviceId, label: d.label || `Camera ${d.deviceId}`, kind: 'videoinput' }));
      devicesLoaded.value = true;

      // Set defaults if not already set
      if (!microphoneDeviceId.value && audioDevices.value[0]) {
        microphoneDeviceId.value = audioDevices.value[0].deviceId;
      }
      if (!cameraDeviceId.value && videoDevices.value[0]) {
        cameraDeviceId.value = videoDevices.value[0].deviceId;
      }
    } catch (error) {
      console.error('[Media] Device enumeration failed:', error);
      audioDevices.value = [];
      videoDevices.value = [];
      devicesLoaded.value = true;
    }
  }

  // Cleanup
  function stopAllTracks() {
    if (localStream.value) {
      for (const track of localStream.value.getTracks()) {
        track.stop();
      }
      localStream.value = null;
    }
    if (screenShareStream.value) {
      for (const track of screenShareStream.value.getTracks()) {
        track.stop();
      }
      screenShareStream.value = null;
    }
    audioTrack.value = null;
    videoTrack.value = null;
    screenShareActive.value = false;
  }

  function reset() {
    stopAllTracks();
    clearRemoteStreams();
    stopSpeakerDetection();
    microphoneDeviceId.value = '';
    cameraDeviceId.value = '';
    audioDevices.value = [];
    videoDevices.value = [];
    devicesLoaded.value = false;
  }

  return {
    // State
    localStream,
    audioTrack,
    videoTrack,
    screenShareStream,
    screenShareActive,
    microphoneDeviceId,
    cameraDeviceId,
    remoteMedia,
    audioContext,
    speakerLevels,
    activeSpeakerId,
    speakerFrame,
    audioDevices,
    videoDevices,
    devicesLoaded,

    // Computed
    hasAudio,
    hasVideo,
    audioEnabled,
    videoEnabled,
    remoteStreams,
    remoteStreamMap,

    // Methods
    setLocalStream,
    setAudioTrack,
    setVideoTrack,
    toggleAudio,
    toggleVideo,
    setMicrophoneDeviceId,
    setCameraDeviceId,
    setScreenShareStream,
    stopScreenShare,
    addRemoteStream,
    removeRemoteStream,
    clearRemoteStreams,
    initAudioContext,
    setupSpeakerDetection,
    stopSpeakerDetection,
    enumerateDevices,
    stopAllTracks,
    reset,
  };
});
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { setActivePinia, createPinia } from 'pinia';
import { useMediaStore } from './media';
import type { MediaDevice } from '../types';

describe('Media Store', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
  });

  it('initializes with correct default state', () => {
    const store = useMediaStore();
    expect(store.localStream).toBeNull();
    expect(store.audioTrack).toBeNull();
    expect(store.videoTrack).toBeNull();
    expect(store.screenShareStream).toBeNull();
    expect(store.screenShareActive).toBe(false);
    expect(store.microphoneDeviceId).toBe('');
    expect(store.cameraDeviceId).toBe('');
    expect(store.remoteMedia.size).toBe(0);
    expect(store.audioContext).toBeNull();
    expect(store.speakerLevels.size).toBe(0);
    expect(store.activeSpeakerId).toBe('');
    expect(store.speakerFrame).toBe(0);
    expect(store.audioDevices.length).toBe(0);
    expect(store.videoDevices.length).toBe(0);
    expect(store.devicesLoaded).toBe(false);
  });

  it('computed hasAudio returns true when audioTrack exists', () => {
    const store = useMediaStore();
    expect(store.hasAudio).toBe(false);
    store.audioTrack = { kind: 'audio', enabled: true } as any;
    expect(store.hasAudio).toBe(true);
  });

  it('computed hasVideo returns true when videoTrack exists', () => {
    const store = useMediaStore();
    expect(store.hasVideo).toBe(false);
    store.videoTrack = { kind: 'video', enabled: true } as any;
    expect(store.hasVideo).toBe(true);
  });

  it('computed audioEnabled returns audioTrack enabled state', () => {
    const store = useMediaStore();
    store.audioTrack = { kind: 'audio', enabled: true } as any;
    expect(store.audioEnabled).toBe(true);
    store.audioTrack = { kind: 'audio', enabled: false } as any;
    expect(store.audioEnabled).toBe(false);
  });

  it('computed videoEnabled returns videoTrack enabled state', () => {
    const store = useMediaStore();
    store.videoTrack = { kind: 'video', enabled: true } as any;
    expect(store.videoEnabled).toBe(true);
    store.videoTrack = { kind: 'video', enabled: false } as any;
    expect(store.videoEnabled).toBe(false);
  });

  it('setLocalStream sets stream and extracts tracks', () => {
    const store = useMediaStore();
    const mockStream = {
      getAudioTracks: () => [{ kind: 'audio', enabled: true, id: 'audio-1' }],
      getVideoTracks: () => [{ kind: 'video', enabled: true, id: 'video-1' }],
    } as any;
    store.setLocalStream(mockStream);
    expect(store.localStream).toStrictEqual(mockStream);
    expect(store.audioTrack).toBeDefined();
    expect(store.videoTrack).toBeDefined();
  });

  it('setAudioTrack replaces audio track in stream', () => {
    const store = useMediaStore();
    const mockStream = {
      getAudioTracks: () => [{ kind: 'audio', enabled: true, stop: vi.fn() }],
      getVideoTracks: () => [],
      removeTrack: vi.fn(),
      addTrack: vi.fn(),
    } as any;
    store.setLocalStream(mockStream);
    const newTrack = { kind: 'audio', enabled: true, id: 'new-audio' } as any;
    store.setAudioTrack(newTrack);
    expect(store.audioTrack).toStrictEqual(newTrack);
    expect(mockStream.removeTrack).toHaveBeenCalled();
    expect(mockStream.addTrack).toHaveBeenCalledWith(newTrack);
  });

  it('setVideoTrack replaces video track in stream', () => {
    const store = useMediaStore();
    const mockStream = {
      getAudioTracks: () => [],
      getVideoTracks: () => [{ kind: 'video', enabled: true, stop: vi.fn() }],
      removeTrack: vi.fn(),
      addTrack: vi.fn(),
    } as any;
    store.setLocalStream(mockStream);
    const newTrack = { kind: 'video', enabled: true, id: 'new-video' } as any;
    store.setVideoTrack(newTrack);
    expect(store.videoTrack).toStrictEqual(newTrack);
    expect(mockStream.removeTrack).toHaveBeenCalled();
    expect(mockStream.addTrack).toHaveBeenCalledWith(newTrack);
  });

  it('toggleAudio toggles audio track enabled state', () => {
    const store = useMediaStore();
    store.audioTrack = { kind: 'audio', enabled: true } as any;
    store.toggleAudio();
    expect(store.audioTrack?.enabled).toBe(false);
    store.toggleAudio();
    expect(store.audioTrack?.enabled).toBe(true);
  });

  it('toggleVideo toggles video track enabled state', () => {
    const store = useMediaStore();
    store.videoTrack = { kind: 'video', enabled: true } as any;
    store.toggleVideo();
    expect(store.videoTrack?.enabled).toBe(false);
    store.toggleVideo();
    expect(store.videoTrack?.enabled).toBe(true);
  });

  it('setMicrophoneDeviceId updates device id', () => {
    const store = useMediaStore();
    store.setMicrophoneDeviceId('mic-123');
    expect(store.microphoneDeviceId).toBe('mic-123');
  });

  it('setCameraDeviceId updates device id', () => {
    const store = useMediaStore();
    store.setCameraDeviceId('cam-123');
    expect(store.cameraDeviceId).toBe('cam-123');
  });

  it('setScreenShareStream sets screen share stream', () => {
    const store = useMediaStore();
    const mockStream = { getTracks: () => [] } as any;
    store.setScreenShareStream(mockStream);
    expect(store.screenShareStream).toStrictEqual(mockStream);
    expect(store.screenShareActive).toBe(true);
    store.setScreenShareStream(null);
    expect(store.screenShareStream).toBeNull();
    expect(store.screenShareActive).toBe(false);
  });

  it('stopScreenShare stops tracks and clears stream', () => {
    const store = useMediaStore();
    const mockTrack = { stop: vi.fn() };
    store.screenShareStream = { getTracks: () => [mockTrack] } as any;
    store.screenShareActive = true;
    store.stopScreenShare();
    expect(mockTrack.stop).toHaveBeenCalled();
    expect(store.screenShareStream).toBeNull();
    expect(store.screenShareActive).toBe(false);
  });

  it('addRemoteStream adds new remote stream', () => {
    const store = useMediaStore();
    const mockStream = { getTracks: () => [{ id: 'track-1' }] } as any;
    store.addRemoteStream('peer-1', mockStream);
    expect(store.remoteMedia.size).toBe(1);
    expect(store.remoteMedia.get('peer-1')?.stream).toStrictEqual(mockStream);
  });

  it('addRemoteStream adds tracks to existing stream', () => {
    const store = useMediaStore();
    const existingStream = { getTracks: () => [{ id: 'track-1' }], addTrack: vi.fn() } as any;
    store.remoteMedia.set('peer-1', { stream: existingStream, source: null, analyser: null, level: 0 });
    const newStream = { getTracks: () => [{ id: 'track-2' }] } as any;
    store.addRemoteStream('peer-1', newStream);
    expect(existingStream.addTrack).toHaveBeenCalled();
  });

  it('removeRemoteStream removes and cleans up stream', () => {
    const store = useMediaStore();
    const mockStream = { getTracks: () => [{ stop: vi.fn() }] } as any;
    const mockSource = { disconnect: vi.fn() };
    const mockAnalyser = { disconnect: vi.fn() };
    store.remoteMedia.set('peer-1', { stream: mockStream, source: mockSource, analyser: mockAnalyser, level: 0 });
    store.speakerLevels.set('peer-1', 0.5);
    store.removeRemoteStream('peer-1');
    expect(store.remoteMedia.size).toBe(0);
    expect(store.speakerLevels.has('peer-1')).toBe(false);
    expect(mockSource.disconnect).toHaveBeenCalled();
    expect(mockAnalyser.disconnect).toHaveBeenCalled();
  });

  it('clearRemoteStreams clears all remote streams', () => {
    const store = useMediaStore();
    const mockStream = { getTracks: () => [{ stop: vi.fn() }] } as any;
    store.remoteMedia.set('peer-1', { stream: mockStream, source: null, analyser: null, level: 0 });
    store.remoteMedia.set('peer-2', { stream: mockStream, source: null, analyser: null, level: 0 });
    store.clearRemoteStreams();
    expect(store.remoteMedia.size).toBe(0);
  });

  it('setMicrophoneDeviceId and setCameraDeviceId update device ids', () => {
    const store = useMediaStore();
    store.setMicrophoneDeviceId('mic-1');
    store.setCameraDeviceId('cam-1');
    expect(store.microphoneDeviceId).toBe('mic-1');
    expect(store.cameraDeviceId).toBe('cam-1');
  });

  it('computed remoteStreams returns array of entries', () => {
    const store = useMediaStore();
    const mockStream = { getTracks: () => [] } as any;
    store.remoteMedia.set('peer-1', { stream: mockStream, source: null, analyser: null, level: 0 });
    store.remoteMedia.set('peer-2', { stream: mockStream, source: null, analyser: null, level: 0 });
    expect(store.remoteStreams.length).toBe(2);
  });

  it('computed remoteStreamMap returns map of peerId to stream', () => {
    const store = useMediaStore();
    const mockStream1 = { getTracks: () => [] } as any;
    const mockStream2 = { getTracks: () => [] } as any;
    store.remoteMedia.set('peer-1', { stream: mockStream1, source: null, analyser: null, level: 0 });
    store.remoteMedia.set('peer-2', { stream: mockStream2, source: null, analyser: null, level: 0 });
    const map = store.remoteStreamMap;
    expect(map.get('peer-1')).toStrictEqual(mockStream1);
    expect(map.get('peer-2')).toStrictEqual(mockStream2);
  });

  it('stopAllTracks stops all local and screen share tracks', () => {
    const store = useMediaStore();
    const localTrack = { stop: vi.fn() };
    const screenTrack = { stop: vi.fn() };
    store.localStream = { getTracks: () => [localTrack] } as any;
    store.screenShareStream = { getTracks: () => [screenTrack] } as any;
    store.stopAllTracks();
    expect(localTrack.stop).toHaveBeenCalled();
    expect(screenTrack.stop).toHaveBeenCalled();
    expect(store.localStream).toBeNull();
    expect(store.screenShareStream).toBeNull();
    expect(store.audioTrack).toBeNull();
    expect(store.videoTrack).toBeNull();
    expect(store.screenShareActive).toBe(false);
  });

  it('reset clears all state', () => {
    const store = useMediaStore();
    store.localStream = { getTracks: () => [] } as any;
    store.screenShareStream = { getTracks: () => [] } as any;
    store.audioTrack = { kind: 'audio' } as any;
    store.videoTrack = { kind: 'video' } as any;
    store.microphoneDeviceId = 'mic-1';
    store.cameraDeviceId = 'cam-1';
    store.audioDevices = [{ deviceId: 'mic-1', label: 'Mic', kind: 'audioinput' }];
    store.videoDevices = [{ deviceId: 'cam-1', label: 'Cam', kind: 'videoinput' }];
    store.devicesLoaded = true;
    store.reset();
    expect(store.localStream).toBeNull();
    expect(store.audioTrack).toBeNull();
    expect(store.videoTrack).toBeNull();
    expect(store.microphoneDeviceId).toBe('');
    expect(store.cameraDeviceId).toBe('');
    expect(store.audioDevices.length).toBe(0);
    expect(store.videoDevices.length).toBe(0);
    expect(store.devicesLoaded).toBe(false);
  });
});
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { useMediaDevices } from './useMediaDevices';
import type { MediaDevice } from '../types';

// Mock MediaStream class (since it's not available in jsdom)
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

describe('useMediaDevices', () => {
  const originalMediaDevices = navigator.mediaDevices;
  const originalPermissions = navigator.permissions;

  beforeEach(() => {
    vi.clearAllMocks();
    vi.stubGlobal('onUnmounted', vi.fn());
    vi.stubGlobal('MediaStream', MockMediaStream);
    vi.stubGlobal('MediaStreamTrack', MockMediaStreamTrack);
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
    // Mock navigator.permissions
    Object.defineProperty(navigator, 'permissions', {
      value: {
        query: vi.fn().mockResolvedValue({ state: 'granted' }),
      },
      configurable: true,
    });
  });

  afterEach(() => {
    Object.defineProperty(navigator, 'mediaDevices', { value: originalMediaDevices, configurable: true });
    Object.defineProperty(navigator, 'permissions', { value: originalPermissions, configurable: true });
    vi.unstubAllGlobals();
  });

  it('enumerateDevices populates audio and video devices', async () => {
    const { enumerateDevices, audioDevices, videoDevices, devicesLoaded } = useMediaDevices();
    await enumerateDevices();

    expect(audioDevices.value).toHaveLength(1);
    expect(audioDevices.value[0]).toEqual({
      deviceId: 'audio-1',
      label: 'Microphone 1',
      kind: 'audioinput',
    });
    expect(videoDevices.value).toHaveLength(1);
    expect(videoDevices.value[0]).toEqual({
      deviceId: 'video-1',
      label: 'Camera 1',
      kind: 'videoinput',
    });
    expect(devicesLoaded.value).toBe(true);
  });

  it('enumerateDevices handles errors gracefully', async () => {
    const { enumerateDevices, audioDevices, videoDevices, devicesLoaded } = useMediaDevices();
    navigator.mediaDevices.enumerateDevices.mockRejectedValueOnce(new Error('Permission denied'));

    await enumerateDevices();

    expect(audioDevices.value).toHaveLength(0);
    expect(videoDevices.value).toHaveLength(0);
    expect(devicesLoaded.value).toBe(true);
  });

  it('captureLocalMedia returns MediaStream', async () => {
    const { captureLocalMedia, localStream } = useMediaDevices();
    const mockStream = new MediaStream();
    navigator.mediaDevices.getUserMedia.mockResolvedValueOnce(mockStream);

    const stream = await captureLocalMedia();

    expect(stream).toBe(mockStream);
    expect(localStream.value).toStrictEqual(mockStream);
  });

  it('captureLocalMedia throws when getUserMedia fails', async () => {
    const { captureLocalMedia } = useMediaDevices();
    navigator.mediaDevices.getUserMedia.mockRejectedValueOnce(new Error('Permission denied'));

    await expect(captureLocalMedia()).rejects.toThrow('Permission denied');
  });

  it('refreshLocalMedia captures with specific device constraints', async () => {
    const { refreshLocalMedia } = useMediaDevices();
    navigator.mediaDevices.getUserMedia.mockResolvedValueOnce(new MediaStream());

    await refreshLocalMedia('audio-1', 'video-1');

    expect(navigator.mediaDevices.getUserMedia).toHaveBeenCalledWith({
      audio: { deviceId: { exact: 'audio-1' } },
      video: { deviceId: { exact: 'video-1' } },
    });
  });

  it('refreshLocalMedia uses default constraints when no deviceId provided', async () => {
    const { refreshLocalMedia } = useMediaDevices();
    navigator.mediaDevices.getUserMedia.mockResolvedValueOnce(new MediaStream());

    await refreshLocalMedia();

    expect(navigator.mediaDevices.getUserMedia).toHaveBeenCalledWith({
      audio: true,
      video: true,
    });
  });

  it('stopAllTracks stops all tracks', () => {
    const { stopAllTracks, localStream, captureLocalMedia } = useMediaDevices();
    const mockTrack = { stop: vi.fn() };
    const mockStream = { getTracks: () => [mockTrack] };
    localStream.value = mockStream as any;

    stopAllTracks();

    expect(mockTrack.stop).toHaveBeenCalled();
    expect(localStream.value).toBeNull();
  });

  it('getAudioTracks returns audio tracks', () => {
    const { getAudioTracks, localStream } = useMediaDevices();
    const audioTrack = { kind: 'audio', stop: vi.fn() };
    const videoTrack = { kind: 'video', stop: vi.fn() };
    localStream.value = { getAudioTracks: () => [audioTrack], getVideoTracks: () => [videoTrack] } as any;

    const tracks = getAudioTracks();
    expect(tracks).toHaveLength(1);
    expect(tracks[0]).toBe(audioTrack);
  });

  it('getVideoTracks returns video tracks', () => {
    const { getVideoTracks, localStream } = useMediaDevices();
    const audioTrack = { kind: 'audio', stop: vi.fn() };
    const videoTrack = { kind: 'video', stop: vi.fn() };
    localStream.value = { getAudioTracks: () => [audioTrack], getVideoTracks: () => [videoTrack] } as any;

    const tracks = getVideoTracks();
    expect(tracks).toHaveLength(1);
    expect(tracks[0]).toBe(videoTrack);
  });

  it('checkPermissions returns granted status', async () => {
    const { checkPermissions } = useMediaDevices();
    navigator.permissions.query.mockResolvedValueOnce({ state: 'granted' }).mockResolvedValueOnce({ state: 'denied' });

    const result = await checkPermissions();

    expect(result).toEqual({ audio: true, video: false });
  });

  it('checkPermissions handles errors', async () => {
    const { checkPermissions } = useMediaDevices();
    navigator.permissions.query.mockRejectedValueOnce(new Error('Not supported'));

    const result = await checkPermissions();

    expect(result).toEqual({ audio: false, video: false });
  });
});
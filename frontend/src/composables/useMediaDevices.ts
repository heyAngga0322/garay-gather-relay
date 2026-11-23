import { ref, onUnmounted, type Ref } from 'vue';
import type { MediaDevice, MediaConstraints } from '../types';

export interface UseMediaDevicesReturn {
  audioDevices: Ref<MediaDevice[]>;
  videoDevices: Ref<MediaDevice[]>;
  devicesLoaded: Ref<boolean>;
  localStream: Ref<MediaStream | null>;
  captureLocalMedia: (constraints?: MediaConstraints) => Promise<MediaStream>;
  refreshLocalMedia: (audioDeviceId?: string, videoDeviceId?: string) => Promise<void>;
  enumerateDevices: () => Promise<void>;
  stopAllTracks: () => void;
  getAudioTracks: () => MediaStreamTrack[];
  getVideoTracks: () => MediaStreamTrack[];
  checkPermissions: () => Promise<{ audio: boolean; video: boolean }>;
}

export function useMediaDevices(): UseMediaDevicesReturn {
  const audioDevices = ref<MediaDevice[]>([]);
  const videoDevices = ref<MediaDevice[]>([]);
  const devicesLoaded = ref(false);
  const localStream = ref<MediaStream | null>(null);

  async function enumerateDevices(): Promise<void> {
    if (!navigator.mediaDevices?.enumerateDevices) {
      devicesLoaded.value = true;
      return;
    }

    try {
      const devices = await navigator.mediaDevices.enumerateDevices();
      audioDevices.value = devices
        .filter(d => d.kind === 'audioinput')
        .map(d => ({ deviceId: d.deviceId, label: d.label || `Microphone ${d.deviceId}`, kind: 'audioinput' }));
      videoDevices.value = devices
        .filter(d => d.kind === 'videoinput')
        .map(d => ({ deviceId: d.deviceId, label: d.label || `Camera ${d.deviceId}`, kind: 'videoinput' }));
      devicesLoaded.value = true;
    } catch (error) {
      console.error('[MediaDevices] Enumeration failed:', error);
      audioDevices.value = [];
      videoDevices.value = [];
      devicesLoaded.value = true;
    }
  }

  async function captureLocalMedia(constraints?: MediaConstraints): Promise<MediaStream> {
    if (!navigator.mediaDevices?.getUserMedia) {
      throw new Error('getUserMedia not supported');
    }

    const defaultConstraints: MediaConstraints = {
      audio: true,
      video: true,
    };

    const finalConstraints = constraints || defaultConstraints;

    try {
      const stream = await navigator.mediaDevices.getUserMedia(finalConstraints);
      localStream.value = stream;
      return stream;
    } catch (error) {
      console.error('[MediaDevices] Capture failed:', error);
      throw error;
    }
  }

  async function refreshLocalMedia(audioDeviceId?: string, videoDeviceId?: string): Promise<void> {
    const audioConstraint = audioDeviceId
      ? { deviceId: { exact: audioDeviceId } }
      : true;
    const videoConstraint = videoDeviceId
      ? { deviceId: { exact: videoDeviceId } }
      : true;

    await captureLocalMedia({ audio: audioConstraint, video: videoConstraint });
  }

  function stopAllTracks(): void {
    if (localStream.value) {
      for (const track of localStream.value.getTracks()) {
        track.stop();
      }
      localStream.value = null;
    }
  }

  function getAudioTracks(): MediaStreamTrack[] {
    return localStream.value?.getAudioTracks() ?? [];
  }

  function getVideoTracks(): MediaStreamTrack[] {
    return localStream.value?.getVideoTracks() ?? [];
  }

  async function checkPermissions(): Promise<{ audio: boolean; video: boolean }> {
    if (!navigator.permissions) {
      return { audio: false, video: false };
    }

    try {
      const [audioPerm, videoPerm] = await Promise.all([
        navigator.permissions.query({ name: 'microphone' as PermissionName }),
        navigator.permissions.query({ name: 'camera' as PermissionName }),
      ]);
      return {
        audio: audioPerm.state === 'granted',
        video: videoPerm.state === 'granted',
      };
    } catch {
      return { audio: false, video: false };
    }
  }

  onUnmounted(() => {
    stopAllTracks();
  });

  return {
    audioDevices,
    videoDevices,
    devicesLoaded,
    localStream,
    captureLocalMedia,
    refreshLocalMedia,
    enumerateDevices,
    stopAllTracks,
    getAudioTracks,
    getVideoTracks,
    checkPermissions,
  };
}
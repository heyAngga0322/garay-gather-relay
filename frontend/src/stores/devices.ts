import { defineStore } from 'pinia';
import { ref, computed } from 'vue';
import type { MediaDevice } from '../types';

export const useDevicesStore = defineStore('devices', () => {
  // Device state (mirrors media store but for UI selection)
  const audioDevices = ref<MediaDevice[]>([]);
  const videoDevices = ref<MediaDevice[]>([]);
  const selectedAudioDeviceId = ref<string>('');
  const selectedVideoDeviceId = ref<string>('');
  const devicesLoaded = ref(false);
  const permissionsGranted = ref<{ audio: boolean; video: boolean }>({ audio: false, video: false });

  // Computed
  const hasAudioDevices = computed(() => audioDevices.value.length > 0);
  const hasVideoDevices = computed(() => videoDevices.value.length > 0);
  const selectedAudioDevice = computed(() =>
    audioDevices.value.find((d: MediaDevice) => d.deviceId === selectedAudioDeviceId.value)
  );
  const selectedVideoDevice = computed(() =>
    videoDevices.value.find((d: MediaDevice) => d.deviceId === selectedVideoDeviceId.value)
  );

  // Methods
  function setAudioDevices(devices: MediaDevice[]) {
    audioDevices.value = devices;
    devicesLoaded.value = true;
    if (!selectedAudioDeviceId.value && devices[0]) {
      selectedAudioDeviceId.value = devices[0].deviceId;
    }
  }

  function setVideoDevices(devices: MediaDevice[]) {
    videoDevices.value = devices;
    if (!selectedVideoDeviceId.value && devices[0]) {
      selectedVideoDeviceId.value = devices[0].deviceId;
    }
  }

  function selectAudioDevice(deviceId: string) {
    selectedAudioDeviceId.value = deviceId;
  }

  function selectVideoDevice(deviceId: string) {
    selectedVideoDeviceId.value = deviceId;
  }

  function setPermissions(audio: boolean, video: boolean) {
    permissionsGranted.value = { audio, video };
  }

  function reset() {
    audioDevices.value = [];
    videoDevices.value = [];
    selectedAudioDeviceId.value = '';
    selectedVideoDeviceId.value = '';
    devicesLoaded.value = false;
    permissionsGranted.value = { audio: false, video: false };
  }

  return {
    // State
    audioDevices,
    videoDevices,
    selectedAudioDeviceId,
    selectedVideoDeviceId,
    devicesLoaded,
    permissionsGranted,

    // Computed
    hasAudioDevices,
    hasVideoDevices,
    selectedAudioDevice,
    selectedVideoDevice,

    // Methods
    setAudioDevices,
    setVideoDevices,
    selectAudioDevice,
    selectVideoDevice,
    setPermissions,
    reset,
  };
});
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { setActivePinia, createPinia } from 'pinia';
import { useDevicesStore } from './devices';
import type { MediaDevice } from '../types';

describe('Devices Store', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
  });

  it('initializes with correct default state', () => {
    const store = useDevicesStore();
    expect(store.audioDevices.length).toBe(0);
    expect(store.videoDevices.length).toBe(0);
    expect(store.selectedAudioDeviceId).toBe('');
    expect(store.selectedVideoDeviceId).toBe('');
    expect(store.devicesLoaded).toBe(false);
    expect(store.permissionsGranted).toEqual({ audio: false, video: false });
  });

  it('computed hasAudioDevices returns true when audio devices exist', () => {
    const store = useDevicesStore();
    expect(store.hasAudioDevices).toBe(false);
    store.setAudioDevices([{ deviceId: 'mic-1', label: 'Mic', kind: 'audioinput' }]);
    expect(store.hasAudioDevices).toBe(true);
  });

  it('computed hasVideoDevices returns true when video devices exist', () => {
    const store = useDevicesStore();
    expect(store.hasVideoDevices).toBe(false);
    store.setVideoDevices([{ deviceId: 'cam-1', label: 'Cam', kind: 'videoinput' }]);
    expect(store.hasVideoDevices).toBe(true);
  });

  it('setAudioDevices sets devices and selects first as default', () => {
    const store = useDevicesStore();
    const devices: MediaDevice[] = [
      { deviceId: 'mic-1', label: 'Mic 1', kind: 'audioinput' },
      { deviceId: 'mic-2', label: 'Mic 2', kind: 'audioinput' },
    ];
    store.setAudioDevices(devices);
    expect(store.audioDevices).toEqual(devices);
    expect(store.selectedAudioDeviceId).toBe('mic-1');
    expect(store.devicesLoaded).toBe(true);
  });

  it('setAudioDevices does not change selected if already set', () => {
    const store = useDevicesStore();
    store.selectedAudioDeviceId = 'mic-2';
    const devices: MediaDevice[] = [
      { deviceId: 'mic-1', label: 'Mic 1', kind: 'audioinput' },
      { deviceId: 'mic-2', label: 'Mic 2', kind: 'audioinput' },
    ];
    store.setAudioDevices(devices);
    expect(store.selectedAudioDeviceId).toBe('mic-2');
  });

  it('setVideoDevices sets devices and selects first as default', () => {
    const store = useDevicesStore();
    const devices: MediaDevice[] = [
      { deviceId: 'cam-1', label: 'Cam 1', kind: 'videoinput' },
      { deviceId: 'cam-2', label: 'Cam 2', kind: 'videoinput' },
    ];
    store.setVideoDevices(devices);
    expect(store.videoDevices).toEqual(devices);
    expect(store.selectedVideoDeviceId).toBe('cam-1');
  });

  it('selectAudioDevice updates selected device id', () => {
    const store = useDevicesStore();
    store.selectAudioDevice('mic-2');
    expect(store.selectedAudioDeviceId).toBe('mic-2');
  });

  it('selectVideoDevice updates selected device id', () => {
    const store = useDevicesStore();
    store.selectVideoDevice('cam-2');
    expect(store.selectedVideoDeviceId).toBe('cam-2');
  });

  it('computed selectedAudioDevice returns matching device', () => {
    const store = useDevicesStore();
    store.setAudioDevices([
      { deviceId: 'mic-1', label: 'Mic 1', kind: 'audioinput' },
      { deviceId: 'mic-2', label: 'Mic 2', kind: 'audioinput' },
    ]);
    store.selectAudioDevice('mic-2');
    expect(store.selectedAudioDevice?.deviceId).toBe('mic-2');
    expect(store.selectedAudioDevice?.label).toBe('Mic 2');
  });

  it('computed selectedVideoDevice returns matching device', () => {
    const store = useDevicesStore();
    store.setVideoDevices([
      { deviceId: 'cam-1', label: 'Cam 1', kind: 'videoinput' },
      { deviceId: 'cam-2', label: 'Cam 2', kind: 'videoinput' },
    ]);
    store.selectVideoDevice('cam-2');
    expect(store.selectedVideoDevice?.deviceId).toBe('cam-2');
    expect(store.selectedVideoDevice?.label).toBe('Cam 2');
  });

  it('setPermissions updates permissions', () => {
    const store = useDevicesStore();
    store.setPermissions(true, false);
    expect(store.permissionsGranted).toEqual({ audio: true, video: false });
    store.setPermissions(false, true);
    expect(store.permissionsGranted).toEqual({ audio: false, video: true });
  });

  it('reset clears all state', () => {
    const store = useDevicesStore();
    store.setAudioDevices([{ deviceId: 'mic-1', label: 'Mic', kind: 'audioinput' }]);
    store.setVideoDevices([{ deviceId: 'cam-1', label: 'Cam', kind: 'videoinput' }]);
    store.selectAudioDevice('mic-1');
    store.selectVideoDevice('cam-1');
    store.setPermissions(true, true);
    store.reset();
    expect(store.audioDevices.length).toBe(0);
    expect(store.videoDevices.length).toBe(0);
    expect(store.selectedAudioDeviceId).toBe('');
    expect(store.selectedVideoDeviceId).toBe('');
    expect(store.devicesLoaded).toBe(false);
    expect(store.permissionsGranted).toEqual({ audio: false, video: false });
  });
});
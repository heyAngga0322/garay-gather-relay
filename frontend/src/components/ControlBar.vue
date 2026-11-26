<script setup lang="ts">
import { ref } from 'vue';

interface Props {
  audioEnabled: boolean;
  videoEnabled: boolean;
  screenShareActive: boolean;
  layout: 'grid' | 'speaker';
  audioDevices: Array<{ deviceId: string; label: string; kind: string }>;
  videoDevices: Array<{ deviceId: string; label: string; kind: string }>;
  selectedAudioDevice: string;
  selectedVideoDevice: string;
}

interface Emits {
  'toggle-audio': [];
  'toggle-video': [];
  'toggle-screen-share': [];
  'switch-microphone': [deviceId: string];
  'switch-camera': [deviceId: string];
  'change-layout': [layout: 'grid' | 'speaker'];
  leave: [];
}

const props = defineProps<Props>();
const emit = defineEmits<Emits>();

function handleAudioToggle() {
  emit('toggle-audio');
}

function handleVideoToggle() {
  emit('toggle-video');
}

function handleScreenShareToggle() {
  emit('toggle-screen-share');
}

function handleMicrophoneChange(event: Event) {
  const target = event.target as HTMLSelectElement;
  emit('switch-microphone', target.value);
}

function handleCameraChange(event: Event) {
  const target = event.target as HTMLSelectElement;
  emit('switch-camera', target.value);
}

function handleLayoutChange(layout: 'grid' | 'speaker') {
  emit('change-layout', layout);
}

function handleLeave() {
  emit('leave');
}
</script>

<template>
  <footer class="controls" aria-label="Meeting controls">
    <div class="control-group">
      <button
        id="micToggle"
        class="button control-button"
        type="button"
        :aria-pressed="audioEnabled"
        :aria-label="audioEnabled ? 'Turn microphone off' : 'Turn microphone on'"
        @click="handleAudioToggle"
      >
        {{ audioEnabled ? 'Mic on' : 'Mic off' }}
      </button>

      <button
        id="cameraToggle"
        class="button control-button"
        type="button"
        :aria-pressed="videoEnabled"
        :aria-label="videoEnabled ? 'Turn camera off' : 'Turn camera on'"
        @click="handleVideoToggle"
      >
        {{ videoEnabled ? 'Camera on' : 'Camera off' }}
      </button>

      <button
        id="screenShareToggle"
        class="button secondary control-button"
        type="button"
        :aria-pressed="screenShareActive"
        :aria-label="screenShareActive ? 'Stop sharing screen' : 'Share screen'"
        @click="handleScreenShareToggle"
      >
        {{ screenShareActive ? 'Stop sharing' : 'Share screen' }}
      </button>
    </div>

    <div class="control-group">
      <label class="device-picker" for="microphoneDevice">
        Mic input
        <select
          id="microphoneDevice"
          :value="selectedAudioDevice"
          aria-label="Microphone device"
          @change="handleMicrophoneChange"
        >
          <option value="">Default microphone</option>
          <option v-for="device in audioDevices" :key="device.deviceId" :value="device.deviceId">
            {{ device.label }}
          </option>
        </select>
      </label>

      <label class="device-picker" for="cameraDevice">
        Camera
        <select
          id="cameraDevice"
          :value="selectedVideoDevice"
          aria-label="Camera device"
          @change="handleCameraChange"
        >
          <option value="">Default camera</option>
          <option v-for="device in videoDevices" :key="device.deviceId" :value="device.deviceId">
            {{ device.label }}
          </option>
        </select>
      </label>
    </div>

    <div class="segmented" role="group" aria-label="Video layout">
      <button
        type="button"
        :aria-pressed="layout === 'grid'"
        data-layout-choice="grid"
        @click="handleLayoutChange('grid')"
      >
        Grid
      </button>
      <button
        type="button"
        :aria-pressed="layout === 'speaker'"
        data-layout-choice="speaker"
        @click="handleLayoutChange('speaker')"
      >
        Speaker
      </button>
    </div>

    <button
      id="leaveMeeting"
      class="button danger control-button"
      type="button"
      @click="handleLeave"
    >
      Leave
    </button>
  </footer>
</template>

<style scoped>
/* Uses global styles from components.css */
</style>
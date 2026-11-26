<script setup lang="ts">
import { ref, onMounted, watch } from 'vue';

interface Props {
  peerId: string;
  isLocal: boolean;
  stream: MediaStream | null;
  name: string;
  state: {
    muted: boolean;
    cameraOn: boolean;
    screenShare: boolean;
  };
  pinned: boolean;
  speaking: boolean;
  featured: boolean;
}

interface Emits {
  pin: [peerId: string];
}

const props = defineProps<Props>();
const emit = defineEmits<Emits>();

const videoRef = ref<HTMLVideoElement>();

function togglePin() {
  emit('pin', props.peerId);
}

function getStateLabels(): string {
  const labels: string[] = [];
  if (props.state.muted) labels.push('Mic off');
  if (!props.state.cameraOn) labels.push('Camera off');
  if (props.state.screenShare) labels.push('Sharing screen');
  return labels.join(' · ');
}

onMounted(() => {
  if (videoRef.value && props.stream) {
    videoRef.value.srcObject = props.stream;
  }
});

watch(() => props.stream, (newStream) => {
  if (videoRef.value && newStream && videoRef.value.srcObject !== newStream) {
    videoRef.value.srcObject = newStream;
  }
}, { immediate: true });
</script>

<template>
  <article
    class="tile"
    :class="{
      'is-pinned': pinned,
      'is-speaking': speaking,
      'is-featured': featured,
    }"
    :data-peer-id="peerId"
  >
    <video
      ref="videoRef"
      autoplay
      playsinline
      :muted.prop="isLocal"
      :class="{ mirror: isLocal }"
      :aria-label="isLocal ? 'Your camera preview' : `Video of ${name}`"
    />
    <div class="tile-info">
      <span class="tile-name">
        {{ name }}{{ isLocal ? ' (you)' : '' }}
      </span>
      <span class="tile-state">{{ getStateLabels() }}</span>
      <button
        v-if="!isLocal"
        class="pin-button"
        type="button"
        :aria-pressed="pinned"
        :aria-label="pinned ? `Unpin ${name}` : `Pin ${name}`"
        @click="togglePin"
      >
        {{ pinned ? 'Unpin' : 'Pin' }}
      </button>
    </div>
  </article>
</template>

<style scoped>
/* Uses global styles from components.css */
</style>
<script setup lang="ts">
import { ref, computed } from 'vue';
import VideoTile from './VideoTile.vue';

interface Props {
  localStream: MediaStream | null;
  remoteStreams: Map<string, MediaStream>;
  participants: Array<{
    peer_id: string;
    display_name: string;
    role: string;
    muted: boolean;
    camera_on: boolean;
    screen_share: boolean;
    connected: boolean;
  }>;
  currentPeerId: string;
  pinnedPeerId: string;
  activeSpeakerId: string;
  layout: 'grid' | 'speaker';
  screenShareActive: boolean;
}

interface Emits {
  pin: [peerId: string];
}

const props = defineProps<Props>();
const emit = defineEmits<Emits>();

const remoteParticipants = computed(() =>
  props.participants.filter(p => p.peer_id !== props.currentPeerId)
);

const featuredPeerId = computed(() => {
  return props.pinnedPeerId || props.activeSpeakerId || props.currentPeerId;
});

function getParticipantState(peerId: string) {
  return props.participants.find(p => p.peer_id === peerId) || {
    peer_id: peerId,
    display_name: peerId === props.currentPeerId ? 'You' : 'Joining...',
    role: 'guest',
    muted: false,
    camera_on: true,
    screen_share: false,
    connected: true,
  };
}

function getStream(peerId: string): MediaStream | null {
  if (peerId === props.currentPeerId) return props.localStream;
  return props.remoteStreams.get(peerId) || null;
}

function isLocal(peerId: string) {
  return peerId === props.currentPeerId;
}

function shouldShow(peerId: string): boolean {
  if (props.layout === 'grid') return true;
  return peerId === featuredPeerId.value;
}
</script>

<template>
  <div
    ref="mediaGridRef"
    class="media-grid"
    :data-layout="layout"
    aria-live="off"
  >
    <!-- Local preview / self tile -->
    <VideoTile
      v-if="localStream"
      :peer-id="currentPeerId"
      :is-local="true"
      :stream="localStream"
      :name="getParticipantState(currentPeerId).display_name"
      :state="{
        muted: getParticipantState(currentPeerId).muted,
        cameraOn: getParticipantState(currentPeerId).camera_on,
        screenShare: screenShareActive,
      }"
      :pinned="false"
      :speaking="activeSpeakerId === currentPeerId"
      :featured="featuredPeerId === currentPeerId"
      @pin="emit('pin', $event)"
    />

    <!-- Remote participants -->
    <VideoTile
      v-for="participant in remoteParticipants"
      :key="participant.peer_id"
      :peer-id="participant.peer_id"
      :is-local="false"
      :stream="getStream(participant.peer_id)"
      :name="participant.display_name"
      :state="{
        muted: participant.muted,
        cameraOn: participant.camera_on,
        screenShare: participant.screen_share,
      }"
      :pinned="pinnedPeerId === participant.peer_id"
      :speaking="activeSpeakerId === participant.peer_id"
      :featured="featuredPeerId === participant.peer_id"
      v-show="shouldShow(participant.peer_id)"
      @pin="emit('pin', $event)"
    />

    <!-- Empty state -->
    <div v-if="!localStream && participants.length === 0" class="empty-state">
      <p>Connecting to media...</p>
    </div>
  </div>
</template>

<style scoped>
.media-grid {
  width: 100%;
  height: 100%;
}

.empty-state {
  grid-column: 1 / -1;
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--muted);
  padding: var(--space-12);
}
</style>
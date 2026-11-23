<script setup lang="ts">
import { ref, onMounted } from 'vue';
import { useRouter } from 'vue-router';
import { useMeetingStore } from '../stores/meeting';
import { useSignalingStore } from '../stores/signaling';
import { createMeeting, getJoinTicket, parseRoomFromInput, getDisplayName, setDisplayName } from '../utils';
import { validateDisplayName } from '../utils/validation';

const router = useRouter();
const meetingStore = useMeetingStore();
const signalingStore = useSignalingStore();

const displayName = ref(getDisplayName() || '');
const roomInput = ref('');
const statusMessage = ref('');
const isError = ref(false);
const isLoading = ref(false);

function setStatus(message: string, error = false) {
  statusMessage.value = message;
  isError.value = error;
}

async function handleCreateMeeting() {
  const validation = validateDisplayName(displayName.value);
  if (!validation.valid) {
    setStatus(validation.error!, true);
    return;
  }

  setDisplayName(displayName.value);
  isLoading.value = true;
  setStatus('Creating room...');

  try {
    const data = await createMeeting(displayName.value.trim());
    meetingStore.setConfig({
      roomId: data.room_id,
      ticket: data.host_ticket,
      displayName: displayName.value.trim(),
      role: 'host',
    });
    await router.push({ name: 'meeting', params: { room: data.room_id } });
  } catch (error) {
    setStatus(error instanceof Error ? error.message : 'Failed to create room', true);
  } finally {
    isLoading.value = false;
  }
}

async function handleJoinMeeting(event: Event) {
  event.preventDefault();

  const validation = validateDisplayName(displayName.value);
  if (!validation.valid) {
    setStatus(validation.error!, true);
    return;
  }

  const room = parseRoomFromInput(roomInput.value);
  if (!room) {
    setStatus('Enter a room code or invite link', true);
    return;
  }

  setDisplayName(displayName.value);
  isLoading.value = true;
  setStatus('Requesting a secure join ticket...');

  try {
    const data = await getJoinTicket(room, displayName.value.trim());
    meetingStore.setConfig({
      roomId: room,
      ticket: data.ticket,
      displayName: displayName.value.trim(),
    });
    await router.push({ name: 'meeting', params: { room } });
  } catch (error) {
    setStatus(error instanceof Error ? error.message : 'Failed to join room', true);
  } finally {
    isLoading.value = false;
  }
}

onMounted(() => {
  // Check for room in URL
  const params = new URLSearchParams(location.search);
  const roomFromUrl = params.get('room') || '';
  if (roomFromUrl) roomInput.value = roomFromUrl;

  // Check for host ticket in sessionStorage
  if (roomFromUrl) {
    const hostTicket = sessionStorage.getItem(`host-ticket:${roomFromUrl}`);
    if (hostTicket && displayName.value) {
      meetingStore.setConfig({
        roomId: roomFromUrl,
        ticket: hostTicket,
        displayName: displayName.value.trim(),
        role: 'host',
      });
      router.push({ name: 'meeting', params: { room: roomFromUrl } });
    }
  }
});
</script>

<template>
  <header class="topbar">
    <div class="brand">
      <span class="brand-mark" aria-hidden="true"></span>
      Garay
    </div>
    <span class="eyebrow">Small rooms, together</span>
  </header>

  <main>
    <section class="entry animate-arrive" aria-labelledby="entryTitle">
      <p class="eyebrow">A quiet place to meet</p>
      <h1 id="entryTitle">Join the conversation</h1>
      <p class="entry-copy">Start a room or enter with an invite from your host.</p>

      <form @submit="handleJoinMeeting" class="form-grid">
        <label for="displayName">Your name
          <input
            id="displayName"
            v-model="displayName"
            type="text"
            maxlength="64"
            autocomplete="name"
            placeholder="Alex Morgan"
            required
            @input="setStatus('')"
          />
        </label>

        <label for="roomInput">Room code or invite link
          <input
            id="roomInput"
            v-model="roomInput"
            type="text"
            autocomplete="url"
            placeholder="Paste an invite link or room code"
            @input="setStatus('')"
          />
        </label>

        <div class="actions">
          <button
            id="createMeeting"
            class="button"
            type="button"
            @click="handleCreateMeeting"
            :disabled="isLoading"
          >
            Create room
          </button>
          <button
            id="joinMeeting"
            class="button secondary"
            type="submit"
            :disabled="isLoading"
          >
            Join room
          </button>
        </div>
      </form>

      <p id="entryStatus" class="notice" role="status" aria-live="polite" :data-error="isError">
        {{ statusMessage }}
      </p>
    </section>
  </main>
</template>

<style scoped>
/* Uses global styles from components.css */
</style>
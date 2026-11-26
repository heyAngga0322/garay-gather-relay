<script setup lang="ts">
import { ref, onMounted, onUnmounted, watch, nextTick } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { useMeetingStore } from '../stores/meeting';
import { useSignalingStore } from '../stores/signaling';
import { useMediaStore } from '../stores/media';
import { useDevicesStore } from '../stores/devices';
import { useWebSocket } from '../composables/useWebSocket';
import { useWebRTC } from '../composables/useWebRTC';
import { useMediaDevices } from '../composables/useMediaDevices';
import { useSpeakerDetection } from '../composables/useSpeakerDetection';
import { useReconnect } from '../composables/useReconnect';
import { buildWsUrl, getIceConfig } from '../utils/api';
import { copyToClipboard } from '../utils/storage';
import { formatTimestamp, escapeHtml, generateId } from '../utils/validation';

import VideoGrid from './VideoGrid.vue';
import RosterSidebar from './RosterSidebar.vue';
import ControlBar from './ControlBar.vue';
import ChatPanel from './ChatPanel.vue';

const route = useRoute();
const router = useRouter();
const meetingStore = useMeetingStore();
const signalingStore = useSignalingStore();
const mediaStore = useMediaStore();
const devicesStore = useDevicesStore();

const { connect, disconnect, send, onMessage, onOpen, onClose } = useWebSocket();
const {
  peerConnection,
  createPeerConnection,
  closePeerConnection,
  createOffer,
  createAnswer,
  setLocalDescription,
  setRemoteDescription,
  addIceCandidate,
  replaceVideoTrack,
  onConnectionStateChange,
  onTrack,
  onIceCandidate,
} = useWebRTC();
const { enumerateDevices, captureLocalMedia, refreshLocalMedia, stopAllTracks, localStream } = useMediaDevices();
const { activeSpeakerId, setupSpeakerDetection, removeSpeakerDetection, clearAll: clearSpeakerDetection } = useSpeakerDetection();
const { reconnect: doReconnect, cancel: cancelReconnect, reset: resetReconnect } = useReconnect();

const mediaGridRef = ref<HTMLDivElement>();
const meetingStatus = ref('');
const isMeetingError = ref(false);
const showLeaveConfirm = ref(false);

let isInitialJoin = true;

function setStatus(message: string, error = false) {
  meetingStatus.value = message;
  isMeetingError.value = error;
}

// Initialize meeting config from route
function initMeetingConfig() {
  const roomId = route.params.room as string;
  const ticket = (route.query.ticket as string) || meetingStore.ticket;
  const displayName = (route.query.display_name as string) || meetingStore.displayName;

  if (!roomId || !ticket || !displayName) {
    router.push({ name: 'entry', query: { error: 'Missing meeting parameters' } });
    return false;
  }

  meetingStore.setConfig({ roomId, ticket, displayName });
  signalingStore.roomId = roomId;
  signalingStore.displayName = displayName;
  return true;
}

// WebSocket message handlers
function setupSignalHandlers() {
  onMessage(handleSignal);
  onOpen(() => {
    setStatus('Signaling connected. Joining media...');
  });
  onClose(() => {
    if (!meetingStore.isLeaving && !meetingStore.isReconnecting) {
      queueReconnect();
    }
  });
}

async function handleSignal(message: any) {
  // Server overwrites these fields - trust server values
  if (message.peer_id && message.type === 'welcome') {
    meetingStore.setPeerId(message.peer_id);
    meetingStore.setRole(message.role || 'guest');
    signalingStore.peerId = message.peer_id;
    signalingStore.role = message.role || 'guest';
  }

  switch (message.type) {
    case 'welcome':
      await handleWelcome(message);
      break;
    case 'roster':
      handleRoster(message);
      break;
    case 'peer-joined':
      handlePeerJoined(message);
      break;
    case 'peer-left':
      handlePeerLeft(message);
      break;
    case 'chat-message':
      handleChatMessage(message);
      break;
    case 'candidate':
      if (message.candidate) await addIceCandidate(message.candidate);
      break;
    case 'answer':
      if (peerConnection.value?.signalingState === 'have-local-offer') {
        await setRemoteDescription({ type: 'answer', sdp: message.sdp });
      }
      break;
    case 'offer':
      if (peerConnection.value?.signalingState === 'have-local-offer') {
        await setLocalDescription({ type: 'rollback' });
      }
      await setRemoteDescription({ type: 'offer', sdp: message.sdp });
      const answer = await createAnswer();
      if (answer) {
        await setLocalDescription(answer);
        send({ type: 'answer', sdp: answer.sdp });
      }
      break;
    case 'relay-error':
      setStatus(message.sdp || 'Media relay reported an error', true);
      break;
    case 'error':
      setStatus(message.sdp || 'The meeting rejected an action', true);
      break;
  }
}

async function handleWelcome(message: any) {
  // Apply initial roster
  handleRoster({ participants: message.participants || [] });

  // Capture local media if not already done
  if (!mediaStore.localStream) {
    try {
      await captureLocalMedia();
    } catch (error) {
      setStatus(`Could not access media devices: ${error instanceof Error ? error.message : 'Permission denied'}`, true);
    }
  }

  // Create peer connection
  let iceServers = [{ urls: ['stun:stun.l.google.com:19302'] }];
  try {
    const config = await getIceConfig();
    if (config.iceServers?.length) iceServers = config.iceServers;
  } catch {
    // Use default STUN
  }

  createPeerConnection(iceServers, mediaStore.localStream!);

  // Create and send offer
  const offer = await createOffer();
  if (offer) {
    await setLocalDescription(offer);
    send({ type: 'offer', sdp: offer.sdp });
  }
}

function handleRoster(message: any) {
  signalingStore.setParticipants(message.participants || []);

  // Sync with meeting store participants
  for (const participant of message.participants || []) {
    if (participant.connected !== false) {
      meetingStore.addOrUpdateParticipant?.(participant);
    }
  }
}

function handlePeerJoined(message: any) {
  if (message.peer_id && message.peer_id !== meetingStore.peerId) {
    signalingStore.addOrUpdateParticipant({
      peer_id: message.peer_id,
      display_name: message.display_name || message.peer_id,
      role: message.role || 'guest',
      muted: message.muted,
      camera_on: message.camera_on,
      screen_share: message.screen_share,
      admitted: true,
      connected: true,
    });
  }
  if (message.participants?.length) {
    handleRoster({ participants: message.participants });
  }
}

function handlePeerLeft(message: any) {
  signalingStore.removeParticipant(message.peer_id);
  mediaStore.removeRemoteStream(message.peer_id);
  removeSpeakerDetection(message.peer_id);
  setStatus(`${message.display_name || 'A participant'} left the meeting.`);
}

function handleChatMessage(message: any) {
  meetingStore.addChatMessage({
    id: generateId(),
    sender_id: message.from,
    sender_name: message.chat_sender,
    sender_role: message.chat_sender_role,
    content: message.chat_message,
    timestamp: message.chat_timestamp,
  });
}

function sendChatMessage(content: string) {
  send({
    type: 'chat',
    chat_message: content,
  });
}

// WebRTC event handlers
function setupWebRTCHandlers() {
  onConnectionStateChange((state) => {
    if (state === 'connected') {
      setStatus(`Connected. Your media is live.${mediaStore.screenShareActive ? ' Sharing screen.' : ''}`, !mediaStore.hasAudio && !mediaStore.hasVideo);
      meetingStore.setConnectionStatus('connected');
      meetingStore.resetReconnectAttempts();
    } else if (state === 'connecting') {
      setStatus('Connecting media...');
      meetingStore.setConnectionStatus('connecting');
    } else if (state === 'failed' || state === 'disconnected') {
      if (!meetingStore.isLeaving && !meetingStore.isReconnecting && !meetingStore.peerRebuildInProgress) {
        rebuildPeerConnection();
      }
    } else if (state === 'closed') {
      if (!meetingStore.isLeaving && !meetingStore.isReconnecting && !meetingStore.peerRebuildInProgress) {
        queueReconnect();
      }
    }
  });

  onTrack((event, peerId) => {
    mediaStore.addRemoteStream(peerId, event.streams[0]);
    setupSpeakerDetection(peerId, event.streams[0]);
  });

  onIceCandidate((candidate) => {
    if (candidate) send({ type: 'candidate', candidate: candidate.toJSON() });
  });
}

// Media handling
function publishLocalState() {
  const audioTrack = mediaStore.localStream?.getAudioTracks()[0];
  const videoTrack = mediaStore.localStream?.getVideoTracks()[0];
  const muted = !audioTrack || !audioTrack.enabled;
  const cameraOn = !!videoTrack?.enabled;

  meetingStore.updateLocalState({ muted, camera_on: cameraOn, screen_share: mediaStore.screenShareActive });

  send({
    type: 'state',
    display_name: meetingStore.displayName,
    muted,
    camera_on: cameraOn,
    screen_share: mediaStore.screenShareActive,
  });
}

async function startScreenShare() {
  try {
    const displayStream = await navigator.mediaDevices.getDisplayMedia({
      video: { frameRate: 30 },
      audio: false,
    });
    mediaStore.setScreenShareStream(displayStream);
    const screenTrack = displayStream.getVideoTracks()[0];
    if (screenTrack) await replaceVideoTrack(screenTrack);
    setStatus('Screen sharing started.');
    publishLocalState();

    screenTrack.addEventListener('ended', () => {
      if (mediaStore.screenShareActive) stopScreenShare(false);
    }, { once: true });
  } catch (error) {
    setStatus(`Screen sharing was cancelled: ${error instanceof Error ? error.message : 'permission denied'}`, true);
  }
}

async function stopScreenShare(showStatus = true) {
  mediaStore.stopScreenShare();
  const cameraTrack = mediaStore.localStream?.getVideoTracks()[0];
  if (cameraTrack) await replaceVideoTrack(cameraTrack);
  if (showStatus) setStatus('Screen sharing stopped.');
  publishLocalState();
}

async function toggleScreenShare() {
  if (mediaStore.screenShareActive) {
    await stopScreenShare();
  } else {
    await startScreenShare();
  }
}

async function toggleAudio() {
  mediaStore.toggleAudio();
  publishLocalState();
}

async function toggleVideo() {
  mediaStore.toggleVideo();
  publishLocalState();
}

async function switchMicrophone(deviceId: string) {
  mediaStore.setMicrophoneDeviceId(deviceId);
  await refreshLocalMedia(deviceId, mediaStore.cameraDeviceId);
}

async function switchCamera(deviceId: string) {
  mediaStore.setCameraDeviceId(deviceId);
  await refreshLocalMedia(mediaStore.microphoneDeviceId, deviceId);
}

// Reconnect logic
function queueReconnect() {
  if (meetingStore.isLeaving || meetingStore.isReconnecting) return;

  doReconnect({
    roomId: meetingStore.roomId,
    displayName: meetingStore.displayName,
    maxAttempts: 5,
    baseDelayMs: 500,
    maxDelayMs: 8000,
    getFreshTicket: async (room, name) => {
      const { getJoinTicket } = await import('@/utils/api');
      const data = await getJoinTicket(room, name);
      return data.ticket;
    },
    onReconnecting: (attempt, max) => {
      meetingStore.setReconnecting(true);
      meetingStore.incrementReconnectAttempts();
      setStatus(`Reconnecting to the meeting (${attempt}/${max})...`);
    },
    onReconnected: async () => {
      meetingStore.setReconnecting(false);
      meetingStore.resetReconnectAttempts();
      await performReconnect();
    },
    onFailed: () => {
      meetingStore.setReconnecting(false);
      setStatus('Connection failed. Leave and rejoin to continue.', true);
    },
  });
}

async function performReconnect() {
  try {
    // Reset state for reconnect
    meetingStore.resetForReconnect();
    signalingStore.resetForReconnect();
    mediaStore.clearRemoteStreams();
    clearSpeakerDetection();
    closePeerConnection();

    // Re-capture local media
    if (!mediaStore.localStream?.getTracks().length) {
      await captureLocalMedia();
    }

    // Create new peer connection
    let iceServers = [{ urls: ['stun:stun.l.google.com:19302'] }];
    try {
      const config = await getIceConfig();
      if (config.iceServers?.length) iceServers = config.iceServers;
    } catch {}

    createPeerConnection(iceServers, mediaStore.localStream!);

    // Connect WebSocket with new ticket (handled by reconnect composable)
    // The actual connection happens after we get the fresh ticket
    // We need to connect with the new ticket here
    // For now, the reconnect composable gets the ticket but we need to use it
    // This is a limitation - we'll need to refactor to pass the ticket back
  } catch (error) {
    console.error('[MeetingView] Reconnect failed:', error);
  }
}

async function rebuildPeerConnection() {
  if (meetingStore.peerRebuildInProgress || meetingStore.isLeaving) return;

  meetingStore.setPeerRebuildInProgress(true);
  setStatus('Media connection degraded. Rebuilding connection...', true);

  closePeerConnection();

  let iceServers = [{ urls: ['stun:stun.l.google.com:19302'] }];
  try {
    const config = await getIceConfig();
    if (config.iceServers?.length) iceServers = config.iceServers;
  } catch {}

  createPeerConnection(iceServers, mediaStore.localStream!);

  const offer = await createOffer();
  if (offer) {
    await setLocalDescription(offer);
    send({ type: 'offer', sdp: offer.sdp });
  }

  meetingStore.setPeerRebuildInProgress(false);
}

async function copyInvite() {
  try {
    await copyToClipboard(`${location.origin}/?room=${encodeURIComponent(meetingStore.roomId)}`);
    setStatus('Invite link copied.');
  } catch {
    setStatus('Failed to copy invite.', true);
  }
}

async function leaveMeeting() {
  meetingStore.setLeaving(true);
  cancelReconnect();
  disconnect();
  closePeerConnection();
  stopAllTracks();
  clearSpeakerDetection();
  meetingStore.reset();
  signalingStore.reset();
  mediaStore.reset();
  devicesStore.reset();

  await router.push({ name: 'entry' });
}

function handleLayoutChange(layout: 'grid' | 'speaker') {
  meetingStore.setLayout(layout);
}

function handlePin(peerId: string) {
  meetingStore.togglePin(peerId);
}

// Initialize
onMounted(async () => {
  if (!initMeetingConfig()) return;

  setupSignalHandlers();
  setupWebRTCHandlers();

  // Enumerate devices
  await enumerateDevices();
  devicesStore.setAudioDevices(mediaStore.audioDevices);
  devicesStore.setVideoDevices(mediaStore.videoDevices);
  devicesStore.selectAudioDevice(mediaStore.microphoneDeviceId);
  devicesStore.selectVideoDevice(mediaStore.cameraDeviceId);

  // Connect to WebSocket
  const wsUrl = buildWsUrl(meetingStore.roomId, meetingStore.ticket, meetingStore.displayName);
  connect(wsUrl);

  setStatus('Signaling connected. Joining media...');
});

onUnmounted(() => {
  leaveMeeting();
});
</script>

<template>
  <div class="meeting">
    <header class="meeting-head">
      <div class="meeting-title">
        <h1 id="meetingTitle">{{ meetingStore.displayName }}'s meeting</h1>
        <span id="roomCode" class="room-code">{{ meetingStore.roomId }}</span>
      </div>
      <button id="copyInvite" class="button secondary has-tooltip" @click="copyInvite" data-tooltip="Copy invite">
        Copy invite
      </button>
    </header>

    <div class="workspace">
      <section class="stage" aria-label="Participant videos">
        <VideoGrid
          ref="mediaGridRef"
          :local-stream="localStream"
          :remote-streams="mediaStore.remoteStreamMap"
          :participants="signalingStore.connectedParticipants"
          :current-peer-id="meetingStore.peerId"
          :pinned-peer-id="meetingStore.pinnedPeerId"
          :active-speaker-id="activeSpeakerId"
          :layout="meetingStore.layout"
          :screen-share-active="mediaStore.screenShareActive"
          @pin="handlePin"
        />
      </section>

      <aside class="roster" aria-labelledby="rosterTitle">
        <RosterSidebar
          :participants="signalingStore.connectedParticipants"
          :current-peer-id="meetingStore.peerId"
          :chat-messages="meetingStore.chatMessages"
          :is-chat-open="meetingStore.isChatOpen"
          :unread-count="meetingStore.unreadChatCount"
          :has-scrolled-up="meetingStore.hasScrolledUp"
          @toggle-chat="meetingStore.setChatOpen"
          @send-chat="sendChatMessage"
          @scroll="meetingStore.setHasScrolledUp"
          @mark-read="meetingStore.markChatRead"
        />
      </aside>
    </div>

    <ControlBar
      :audio-enabled="mediaStore.audioEnabled"
      :video-enabled="mediaStore.videoEnabled"
      :screen-share-active="mediaStore.screenShareActive"
      :layout="meetingStore.layout"
      :audio-devices="devicesStore.audioDevices"
      :video-devices="devicesStore.videoDevices"
      :selected-audio-device="mediaStore.microphoneDeviceId"
      :selected-video-device="mediaStore.cameraDeviceId"
      @toggle-audio="toggleAudio"
      @toggle-video="toggleVideo"
      @toggle-screen-share="toggleScreenShare"
      @switch-microphone="switchMicrophone"
      @switch-camera="switchCamera"
      @change-layout="handleLayoutChange"
      @leave="leaveMeeting"
    />

    <p id="meetingStatus" class="notice" role="status" aria-live="polite" :data-error="isMeetingError">
      {{ meetingStatus }}
    </p>
  </div>
</template>

<style scoped>
/* Uses global styles from components.css */
</style>
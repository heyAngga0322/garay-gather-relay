import { ref, onUnmounted, type Ref } from 'vue';

export interface SpeakerInfo {
  peerId: string;
  level: number;
}

export interface UseSpeakerDetectionReturn {
  activeSpeakerId: Ref<string>;
  speakerLevels: Ref<Map<string, number>>;
  setupSpeakerDetection: (peerId: string, stream: MediaStream) => void;
  removeSpeakerDetection: (peerId: string) => void;
  clearAll: () => void;
}

export function useSpeakerDetection(): UseSpeakerDetectionReturn {
  const audioContext = ref<AudioContext | null>(null);
  const speakerSources = ref<Map<string, MediaStreamAudioSourceNode>>(new Map());
  const speakerAnalysers = ref<Map<string, AnalyserNode>>(new Map());
  const speakerLevels = ref<Map<string, number>>(new Map());
  const activeSpeakerId = ref<string>('');
  const speakerFrame = ref<number>(0);

  async function ensureAudioContext(): Promise<AudioContext | null> {
    if (!audioContext.value) {
      try {
        audioContext.value = new AudioContext();
      } catch (error) {
        console.warn('[SpeakerDetection] AudioContext creation failed:', error);
        return null;
      }
    }
    if (audioContext.value.state === 'suspended') {
      try {
        await audioContext.value.resume();
      } catch (error) {
        console.warn('[SpeakerDetection] AudioContext resume failed:', error);
        return null;
      }
    }
    return audioContext.value;
  }

  function setupSpeakerDetection(peerId: string, stream: MediaStream): void {
    ensureAudioContext().then((ctx) => {
      if (!ctx) return;

      try {
        const source = ctx.createMediaStreamSource(stream);
        const analyser = ctx.createAnalyser();
        analyser.fftSize = 512;
        source.connect(analyser);

        speakerSources.value.set(peerId, source);
        speakerAnalysers.value.set(peerId, analyser);
        speakerLevels.value.set(peerId, 0);

        if (!speakerFrame.value) {
          speakerFrame.value = requestAnimationFrame(sampleSpeakerLevels);
        }
      } catch (error) {
        console.warn('[SpeakerDetection] Setup failed for', peerId, error);
        activeSpeakerId.value = peerId;
      }
    });
  }

  function removeSpeakerDetection(peerId: string): void {
    const source = speakerSources.value.get(peerId);
    const analyser = speakerAnalysers.value.get(peerId);

    if (source) {
      source.disconnect();
      speakerSources.value.delete(peerId);
    }
    if (analyser) {
      analyser.disconnect();
      speakerAnalysers.value.delete(peerId);
    }
    speakerLevels.value.delete(peerId);

    if (speakerSources.value.size === 0 && speakerFrame.value) {
      cancelAnimationFrame(speakerFrame.value);
      speakerFrame.value = 0;
    }
  }

  function sampleSpeakerLevels(): void {
    let loudestPeer = '';
    let loudestLevel = 0;

    for (const [peerId, analyser] of speakerAnalysers.value) {
      const samples = new Uint8Array(analyser.fftSize);
      analyser.getByteTimeDomainData(samples);

      let sum = 0;
      for (const sample of samples) {
        const value = (sample - 128) / 128;
        sum += value * value;
      }
      const level = Math.sqrt(sum / samples.length);
      speakerLevels.value.set(peerId, level);

      if (level > loudestLevel) {
        loudestLevel = level;
        loudestPeer = peerId;
      }
    }

    if (loudestLevel > 0.035) {
      activeSpeakerId.value = loudestPeer;
    }

    if (speakerAnalysers.value.size > 0) {
      speakerFrame.value = requestAnimationFrame(sampleSpeakerLevels);
    } else {
      speakerFrame.value = 0;
    }
  }

  function clearAll(): void {
    if (speakerFrame.value) {
      cancelAnimationFrame(speakerFrame.value);
      speakerFrame.value = 0;
    }
    for (const source of speakerSources.value.values()) {
      source.disconnect();
    }
    for (const analyser of speakerAnalysers.value.values()) {
      analyser.disconnect();
    }
    speakerSources.value.clear();
    speakerAnalysers.value.clear();
    speakerLevels.value.clear();
    activeSpeakerId.value = '';
    if (audioContext.value) {
      audioContext.value.close().catch(() => {});
      audioContext.value = null;
    }
  }

  onUnmounted(() => {
    clearAll();
  });

  return {
    activeSpeakerId,
    speakerLevels,
    setupSpeakerDetection,
    removeSpeakerDetection,
    clearAll,
  };
}
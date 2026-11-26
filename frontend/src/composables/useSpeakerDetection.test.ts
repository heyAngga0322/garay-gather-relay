import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { useSpeakerDetection } from './useSpeakerDetection';

describe('useSpeakerDetection', () => {
  const originalAudioContext = global.AudioContext;
  const originalRequestAnimationFrame = global.requestAnimationFrame;
  const originalCancelAnimationFrame = global.cancelAnimationFrame;

  let rafCallback: FrameRequestCallback | null = null;

  beforeEach(() => {
    // Mock AudioContext
    global.AudioContext = vi.fn().mockImplementation(() => ({
      state: 'running',
      createMediaStreamSource: vi.fn().mockReturnValue({ connect: vi.fn(), disconnect: vi.fn() }),
      createAnalyser: vi.fn().mockReturnValue({
        fftSize: 512,
        connect: vi.fn(),
        disconnect: vi.fn(),
        getByteTimeDomainData: vi.fn(),
      }),
      resume: vi.fn().mockResolvedValue(undefined),
      close: vi.fn().mockResolvedValue(undefined),
    }));

    // Mock requestAnimationFrame to NOT run callback immediately
    // This avoids infinite recursion in sampleSpeakerLevels
    rafCallback = null;
    global.requestAnimationFrame = vi.fn((cb: FrameRequestCallback) => {
      rafCallback = cb;
      return 1; // Return a fake frame ID
    });
    global.cancelAnimationFrame = vi.fn((id: number) => {});

    vi.stubGlobal('onUnmounted', vi.fn());
  });

  afterEach(() => {
    global.AudioContext = originalAudioContext;
    global.requestAnimationFrame = originalRequestAnimationFrame;
    global.cancelAnimationFrame = originalCancelAnimationFrame;
    vi.clearAllMocks();
    rafCallback = null;
  });

  it('initializes with correct default state', () => {
    const { activeSpeakerId, speakerLevels } = useSpeakerDetection();
    expect(activeSpeakerId.value).toBe('');
    expect(speakerLevels.value.size).toBe(0);
  });

  it('setupSpeakerDetection creates audio context and analyser', async () => {
    const { setupSpeakerDetection, activeSpeakerId } = useSpeakerDetection();
    const mockStream = new MediaStream();

    setupSpeakerDetection('peer-1', mockStream);

    // Wait for async ensureAudioContext
    await Promise.resolve();
    await Promise.resolve();

    expect(global.AudioContext).toHaveBeenCalled();
    expect(activeSpeakerId.value).toBe('');
  });

  it('setupSpeakerDetection handles AudioContext creation failure gracefully', async () => {
    const { setupSpeakerDetection, activeSpeakerId } = useSpeakerDetection();
    (global.AudioContext as any).mockImplementationOnce(() => {
      throw new Error('AudioContext not supported');
    });
    const mockStream = new MediaStream();

    setupSpeakerDetection('peer-1', mockStream);
    await Promise.resolve();
    await Promise.resolve();

    // When AudioContext creation fails, ensureAudioContext returns null
    // and setupSpeakerDetection returns early without setting activeSpeakerId
    expect(activeSpeakerId.value).toBe('');
  });

  it('removeSpeakerDetection cleans up resources', async () => {
    const { setupSpeakerDetection, removeSpeakerDetection, speakerLevels } = useSpeakerDetection();
    const mockStream = new MediaStream();

    setupSpeakerDetection('peer-1', mockStream);
    await Promise.resolve();
    await Promise.resolve();

    expect(speakerLevels.value.has('peer-1')).toBe(true);

    removeSpeakerDetection('peer-1');

    expect(speakerLevels.value.has('peer-1')).toBe(false);
  });

  it('clearAll cleans up all resources', async () => {
    const { setupSpeakerDetection, clearAll, speakerLevels, activeSpeakerId } = useSpeakerDetection();
    const mockStream = new MediaStream();

    setupSpeakerDetection('peer-1', mockStream);
    setupSpeakerDetection('peer-2', mockStream);
    await Promise.resolve();
    await Promise.resolve();

    expect(speakerLevels.value.size).toBe(2);

    clearAll();

    expect(speakerLevels.value.size).toBe(0);
    expect(activeSpeakerId.value).toBe('');
  });
});
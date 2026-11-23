export interface MediaDevice {
  deviceId: string;
  label: string;
  kind: 'audioinput' | 'videoinput' | 'audiooutput';
}

export interface MediaConstraints {
  audio: boolean | MediaTrackConstraints;
  video: boolean | MediaTrackConstraints;
}

export interface LocalMediaState {
  stream: MediaStream | null;
  audioTrack: MediaStreamTrack | null;
  videoTrack: MediaStreamTrack | null;
  screenShareStream: MediaStream | null;
  screenShareActive: boolean;
  microphoneDeviceId: string;
  cameraDeviceId: string;
}

export interface RemoteMediaState {
  stream: MediaStream;
  source: MediaStreamAudioSourceNode | null;
  analyser: AnalyserNode | null;
  level: number;
}

export interface SpeakerInfo {
  peerId: string;
  level: number;
}
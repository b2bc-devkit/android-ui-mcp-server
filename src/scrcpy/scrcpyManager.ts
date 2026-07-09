/**
 * Scrcpy session manager — the server-side half of the "Live Preview"
 * feature.
 *
 * Wraps `@yume-chan/adb-scrcpy` (which in turn pushes/starts the scrcpy
 * server on-device, sets up the ADB reverse tunnel, and parses the scrcpy
 * protocol) into a small per-device-serial session object that:
 * - Emits raw H.264 Annex B video packets (config + data) as they arrive.
 * - Accepts touch/back input and forwards it to the device's control socket.
 *
 * One session is kept per device serial; multiple sessions (i.e. multiple
 * devices being previewed at once) are supported transparently, each fully
 * independent.
 */

import { EventEmitter } from 'node:events';
import type { Adb } from '@yume-chan/adb';
import { AdbScrcpyClient, AdbScrcpyOptions3_1 } from '@yume-chan/adb-scrcpy';
import type { ScrcpyMediaStreamPacket } from '@yume-chan/scrcpy';
import {
  AndroidMotionEventAction,
  AndroidMotionEventButton,
  DefaultServerPath,
} from '@yume-chan/scrcpy';
import { ReadableStream, WritableStream } from '@yume-chan/stream-extra';
import { readScrcpyServerBinary, SCRCPY_SERVER_VERSION } from './scrcpyServerBinary.js';

/** A single normalized (0..1) touch/pointer event from the Live Preview UI. */
export interface LivePreviewTouchInput {
  action: 'down' | 'move' | 'up' | 'cancel';
  /** Horizontal position, normalized to the video frame (0 = left, 1 = right). */
  x: number;
  /** Vertical position, normalized to the video frame (0 = top, 1 = bottom). */
  y: number;
}

const TOUCH_ACTION_MAP: Record<LivePreviewTouchInput['action'], AndroidMotionEventAction> = {
  down: AndroidMotionEventAction.Down,
  move: AndroidMotionEventAction.Move,
  up: AndroidMotionEventAction.Up,
  cancel: AndroidMotionEventAction.Cancel,
};

/** Single active scrcpy session for one device serial. */
class ScrcpySession extends EventEmitter {
  readonly serial: string;
  private client: AdbScrcpyClient<AdbScrcpyOptions3_1<true>> | null = null;
  private videoWidth = 0;
  private videoHeight = 0;
  private closed = false;

  constructor(serial: string) {
    super();
    this.serial = serial;
  }

  /** Starts the scrcpy server on the device and begins streaming video. */
  async start(adb: Adb): Promise<void> {
    const serverBuffer = await readScrcpyServerBinary();

    await AdbScrcpyClient.pushServer(
      adb,
      new ReadableStream<Uint8Array>({
        start(controller) {
          controller.enqueue(new Uint8Array(serverBuffer));
          controller.close();
        },
      }),
    );

    const options = new AdbScrcpyOptions3_1<true>(
      {
        video: true,
        audio: false,
        control: true,
        videoCodec: 'h264',
        maxSize: 1024,
        sendDummyByte: false,
        clipboardAutosync: false,
      },
      { version: SCRCPY_SERVER_VERSION },
    );

    const client = await AdbScrcpyClient.start(adb, DefaultServerPath, options);
    this.client = client;

    void client.output
      .pipeTo(
        new WritableStream({
          write: (line) => {
            this.emit('log', line);
          },
        }),
      )
      .catch(() => {
        /* best-effort: server exited, close() will surface it */
      });

    void client.exited.then(() => {
      if (!this.closed) this.emit('closed');
    });

    const videoStreamPromise = client.videoStream;
    if (!videoStreamPromise) {
      throw new Error('Scrcpy video stream was disabled unexpectedly.');
    }

    const videoStream = await videoStreamPromise;
    this.videoWidth = videoStream.width;
    this.videoHeight = videoStream.height;
    videoStream.sizeChanged((size: { width: number; height: number }) => {
      this.videoWidth = size.width;
      this.videoHeight = size.height;
      this.emit('resize', size);
    });

    this.emit('metadata', {
      codec: videoStream.metadata.codec,
      width: this.videoWidth,
      height: this.videoHeight,
    });

    void videoStream.stream
      .pipeTo(
        new WritableStream<ScrcpyMediaStreamPacket>({
          write: (packet) => {
            this.emit('video', packet);
          },
        }),
      )
      .catch((error: unknown) => {
        if (!this.closed) this.emit('error', error);
      });
  }

  /** Sends a normalized touch/pointer event to the device via the control socket. */
  async injectTouch(input: LivePreviewTouchInput): Promise<void> {
    const controller = this.client?.controller;
    if (!controller || !this.videoWidth || !this.videoHeight) return;

    const action = TOUCH_ACTION_MAP[input.action];
    if (action === undefined) return;

    const pointerX = Math.max(0, Math.min(1, input.x)) * this.videoWidth;
    const pointerY = Math.max(0, Math.min(1, input.y)) * this.videoHeight;

    const isDown = input.action === 'down' || input.action === 'move';

    await controller.injectTouch({
      action,
      pointerId: -4n, // PointerId.VirtualFinger
      pointerX: Math.round(pointerX),
      pointerY: Math.round(pointerY),
      videoWidth: this.videoWidth,
      videoHeight: this.videoHeight,
      pressure: isDown ? 1 : 0,
      actionButton: AndroidMotionEventButton.Primary,
      buttons: isDown ? AndroidMotionEventButton.Primary : AndroidMotionEventButton.None,
    });
  }

  /** Sends a "back" key press to the device. */
  async injectBack(): Promise<void> {
    await this.client?.controller?.backOrScreenOn(AndroidMotionEventAction.Down);
    await this.client?.controller?.backOrScreenOn(AndroidMotionEventAction.Up);
  }

  /** Stops the scrcpy server and releases all resources for this session. */
  async stop(): Promise<void> {
    if (this.closed) return;
    this.closed = true;
    try {
      await this.client?.close();
    } catch {
      // best-effort
    }
  }
}

/** Registry of active Live Preview sessions, keyed by device serial. */
class ScrcpySessionManager {
  private sessions = new Map<string, ScrcpySession>();

  get(serial: string): ScrcpySession | undefined {
    return this.sessions.get(serial);
  }

  async start(serial: string, adb: Adb): Promise<ScrcpySession> {
    const existing = this.sessions.get(serial);
    if (existing) {
      await existing.stop();
      this.sessions.delete(serial);
    }

    const session = new ScrcpySession(serial);
    this.sessions.set(serial, session);
    session.once('closed', () => {
      if (this.sessions.get(serial) === session) this.sessions.delete(serial);
    });

    try {
      await session.start(adb);
    } catch (error) {
      this.sessions.delete(serial);
      throw error;
    }

    return session;
  }

  async stop(serial: string): Promise<void> {
    const session = this.sessions.get(serial);
    if (!session) return;
    this.sessions.delete(serial);
    await session.stop();
  }
}

/** Process-wide singleton registry of Live Preview scrcpy sessions. */
export const scrcpySessionManager = new ScrcpySessionManager();

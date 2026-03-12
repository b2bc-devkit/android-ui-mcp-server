declare module 'tesseract.js' {
  export interface Word {
    text: string;
    confidence: number;
    bbox: { x0: number; y0: number; x1: number; y1: number };
  }

  export interface Line {
    text: string;
    confidence: number;
    bbox: { x0: number; y0: number; x1: number; y1: number };
  }

  export interface RecognizeResult {
    data: {
      text: string;
      confidence: number;
      words: Word[];
      lines: Line[];
    };
  }

  export interface RecognizeOptions {
    logger?: (info: unknown) => void;
  }

  export function recognize(
    image: string | Buffer,
    language: string,
    options?: RecognizeOptions
  ): Promise<RecognizeResult>;
}

declare module 'ws' {
  import { EventEmitter } from 'events';

  export type Data = string | Buffer | ArrayBuffer | Buffer[];

  class WebSocket extends EventEmitter {
    constructor(address: string);
    send(data: string): void;
    close(): void;
    on(event: 'open', listener: () => void): this;
    on(event: 'message', listener: (data: Data) => void): this;
    on(event: 'error', listener: (error: Error) => void): this;
    on(event: 'close', listener: () => void): this;
  }

  export default WebSocket;
}

declare module 'pixelmatch' {
  function pixelmatch(
    img1: Buffer | Uint8Array,
    img2: Buffer | Uint8Array,
    output: Buffer | Uint8Array | null,
    width: number,
    height: number,
    options?: { threshold?: number }
  ): number;

  export default pixelmatch;
}

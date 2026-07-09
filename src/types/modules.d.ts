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
    options?: RecognizeOptions,
  ): Promise<RecognizeResult>;
}

import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import path from 'node:path';

export default defineConfig({
  plugins: [react()],
  root: path.resolve(__dirname),
  resolve: {
    extensions: ['.tsx', '.ts', '.jsx', '.js', '.mjs', '.json']
  },
  build: {
    outDir: path.resolve(__dirname, 'dist'),
    emptyOutDir: true,
    // antd is ~800 kB minified and cannot be safely split into sub-module
    // chunks due to circular dependencies between its internal modules
    // (causes TDZ errors at runtime). We accept the size and rely on
    // React.lazy() for code-splitting our own components instead.
    chunkSizeWarningLimit: 900,
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (!id.includes('node_modules')) return undefined;
          const modulePath = id.split('node_modules/')[1];
          if (!modulePath) return undefined;

          const segments = modulePath.split('/');
          const packageName = segments[0].startsWith('@')
            ? `${segments[0]}/${segments[1] ?? ''}`
            : segments[0];

          // ── React core ──────────────────────────────────────────────────
          if (
            packageName === 'react' ||
            packageName === 'react-dom' ||
            packageName === 'scheduler'
          ) {
            return 'vendor-react';
          }

          // ── Socket.io ───────────────────────────────────────────────────
          if (
            packageName === 'socket.io-client' ||
            packageName === 'socket.io-parser' ||
            packageName === '@socket.io/component-emitter' ||
            packageName === 'engine.io-client' ||
            packageName === 'engine.io-parser'
          ) {
            return 'vendor-socket';
          }

          // ── Ant Design icons (large standalone package, safe to split) ──
          if (packageName === '@ant-design/icons') {
            return 'vendor-antd-icons';
          }

          // ── Ant Design CSS-in-JS runtime (safe to split) ────────────────
          if (
            packageName === '@ant-design/cssinjs' ||
            packageName === '@ant-design/icons-svg' ||
            packageName === '@ant-design/fast-color' ||
            packageName === '@ant-design/colors'
          ) {
            return 'vendor-antd-cssinjs';
          }

          // ── Ant Design core + rc-* primitives (single chunk — see note) ─
          // antd internal modules have circular dependencies. Splitting them
          // into separate chunks causes "Cannot access X before initialization"
          // TDZ errors at runtime. Keep everything in one chunk.
          if (
            packageName === 'antd' ||
            packageName.startsWith('@ant-design/') ||
            packageName.startsWith('@rc-component/') ||
            packageName.startsWith('rc-')
          ) {
            return 'vendor-antd';
          }

          // ── Markdown rendering ──────────────────────────────────────────
          if (
            packageName === 'react-markdown' ||
            packageName === 'remark-gfm' ||
            packageName === 'remark-parse' ||
            packageName === 'remark-rehype' ||
            packageName === 'unified' ||
            packageName === 'micromark-*' ||
            packageName === 'mdast-*' ||
            packageName === 'hast-*' ||
            packageName === 'unist-*' ||
            packageName === 'vfile' ||
            packageName === 'vfile-message' ||
            packageName === 'bail' ||
            packageName === 'trough' ||
            packageName === 'is-plain-obj' ||
            packageName === 'comma-separated-tokens' ||
            packageName === 'space-separated-tokens' ||
            packageName === 'property-information' ||
            packageName === 'estree-util-*' ||
            packageName === 'trim-lines' ||
            packageName === 'html-url-attributes' ||
            packageName === 'ccount' ||
            packageName === 'character-entities' ||
            packageName === 'decode-named-character-reference' ||
            packageName === 'markdown-table' ||
            packageName === 'zwitch'
          ) {
            return 'vendor-markdown';
          }

          // ── SimpleBar ───────────────────────────────────────────────────
          if (
            packageName === 'simplebar' ||
            packageName === 'simplebar-react' ||
            packageName === 'simplebar-core'
          ) {
            return 'vendor-simplebar';
          }

          return undefined;
        }
      }
    }
  }
});

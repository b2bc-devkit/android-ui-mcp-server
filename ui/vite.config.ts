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
    chunkSizeWarningLimit: 600,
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

          // ── Ant Design icons (large standalone package) ─────────────────
          if (packageName === '@ant-design/icons') {
            return 'vendor-antd-icons';
          }

          // ── Ant Design CSS-in-JS runtime ────────────────────────────────
          if (
            packageName === '@ant-design/cssinjs' ||
            packageName === '@ant-design/icons-svg' ||
            packageName === '@ant-design/fast-color' ||
            packageName === '@ant-design/colors'
          ) {
            return 'vendor-antd-cssinjs';
          }

          // ── Ant Design core ─────────────────────────────────────────────
          if (packageName === 'antd') {
            // Split heavy antd sub-modules into their own chunks
            const subPath = modulePath.split('/').slice(2).join('/');
            if (subPath.startsWith('date-picker') || subPath.startsWith('calendar') || subPath.startsWith('time-picker')) {
              return 'vendor-antd-date';
            }
            if (subPath.startsWith('table') || subPath.startsWith('list')) {
              return 'vendor-antd-table';
            }
            if (subPath.startsWith('form') || subPath.startsWith('input') || subPath.startsWith('input-number')) {
              return 'vendor-antd-form';
            }
            if (subPath.startsWith('modal') || subPath.startsWith('drawer') || subPath.startsWith('popover') || subPath.startsWith('popconfirm') || subPath.startsWith('tooltip')) {
              return 'vendor-antd-overlay';
            }
            if (subPath.startsWith('select') || subPath.startsWith('cascader') || subPath.startsWith('tree-select') || subPath.startsWith('auto-complete')) {
              return 'vendor-antd-select';
            }
            if (subPath.startsWith('upload') || subPath.startsWith('transfer') || subPath.startsWith('tree')) {
              return 'vendor-antd-data';
            }
            // Split remaining antd core into two roughly equal chunks
            // by first letter to stay under the 600 kB limit.
            if (subPath && !subPath.startsWith('_util')) {
              const firstChar = subPath[0];
              if (firstChar >= 'a' && firstChar <= 'm') {
                return 'vendor-antd-a-m';
              }
              return 'vendor-antd-n-z';
            }
            return 'vendor-antd';
          }
          if (packageName.startsWith('@ant-design/')) {
            return 'vendor-antd';
          }

          // ── rc-* / @rc-component (Ant Design underlying primitives) ─────
          if (
            packageName.startsWith('@rc-component/') ||
            packageName.startsWith('rc-')
          ) {
            return 'vendor-rc';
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

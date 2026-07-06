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

          if (
            packageName === 'react' ||
            packageName === 'react-dom' ||
            packageName === 'scheduler'
          ) {
            return 'vendor-react';
          }

          if (
            packageName === 'socket.io-client' ||
            packageName === 'socket.io-parser' ||
            packageName === '@socket.io/component-emitter' ||
            packageName === 'engine.io-client' ||
            packageName === 'engine.io-parser'
          ) {
            return 'vendor-socket';
          }

          if (
            packageName === 'antd' ||
            packageName.startsWith('@ant-design/')
          ) {
            if (
              packageName === '@ant-design/colors' ||
              packageName === '@ant-design/fast-color'
            ) {
              return 'vendor-antd-color';
            }

            return 'vendor-antd';
          }

          if (
            packageName.startsWith('@rc-component/') ||
            packageName.startsWith('rc-')
          ) {
            return 'vendor-antd';
          }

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

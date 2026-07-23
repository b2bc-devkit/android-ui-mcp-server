import path from 'node:path';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';
import circularDependency from 'vite-plugin-circular-dependency';

/**
 * Remove `crossorigin` attributes from the built HTML. Tauri v2 on macOS
 * loads the frontend from a custom protocol (`tauri://localhost` / `http://
 * tauri.localhost`) which does not send CORS headers for module scripts.
 * Browsers block crossorigin module/preload requests without proper CORS
 * headers, so the scripts silently fail to load and the app renders a blank
 * page. The attribute is unnecessary for a same-origin Tauri webview.
 */
function removeCrossorigin(): import('vite').Plugin {
  return {
    name: 'remove-crossorigin',
    transformIndexHtml(html) {
      return html.replace(/\s+crossorigin(?:="[^"]*")?/g, '');
    },
  };
}

export default defineConfig({
  plugins: [
    react(),
    removeCrossorigin(),
    // Fail the build if circular dependencies are detected in our source code.
    // This catches TDZ (Temporal Dead Zone) runtime errors at build time,
    // e.g. "ReferenceError: Cannot access 'X' before initialization".
    circularDependency({
      // Only scan our own source — node_modules cycles are out of our control.
      exclude: [/node_modules/, /\.git/],
      // Throw an error (fail the build) when circular imports are found.
      circleImportThrowErr: true,
      // Also write a report file for easier debugging.
      outputFilePath: './circular-dependency-report',
    }),
  ],
  root: path.resolve(__dirname),
  resolve: {
    extensions: ['.tsx', '.ts', '.jsx', '.js', '.mjs', '.json'],
  },
  build: {
    outDir: path.resolve(__dirname, 'dist'),
    emptyOutDir: true,
    chunkSizeWarningLimit: 2000,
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

          if (packageName === 'antd' || packageName.startsWith('@ant-design/')) {
            if (packageName === '@ant-design/colors' || packageName === '@ant-design/fast-color') {
              return 'vendor-antd-color';
            }

            return 'vendor-antd';
          }

          if (packageName.startsWith('@rc-component/') || packageName.startsWith('rc-')) {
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
        },
      },
    },
  },
  test: {
    environment: 'node',
    include: ['src/**/*.test.ts'],
  },
});

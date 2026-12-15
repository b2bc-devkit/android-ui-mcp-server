import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { App as AntApp } from 'antd';
import React from 'react';
import { createRoot } from 'react-dom/client';
import { App } from './App';
import { ErrorBoundary } from './components/ErrorBoundary.js';
import '@fontsource-variable/inter';
import '@fontsource-variable/jetbrains-mono';
import 'antd/dist/reset.css';
import 'simplebar/dist/simplebar.min.css';
import './styles.css';

const queryClient = new QueryClient();

// oxlint-disable-next-line typescript/no-non-null-assertion
createRoot(document.querySelector('#root')!).render(
  <React.StrictMode>
    <QueryClientProvider client={queryClient}>
      <AntApp>
        <ErrorBoundary>
          <App />
        </ErrorBoundary>
      </AntApp>
    </QueryClientProvider>
  </React.StrictMode>,
);

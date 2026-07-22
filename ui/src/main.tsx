import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { App as AntApp } from 'antd';
import React from 'react';
import { createRoot } from 'react-dom/client';
import { App } from './App';
import 'antd/dist/reset.css';
import 'simplebar/dist/simplebar.min.css';
import './styles.css';

const queryClient = new QueryClient();

// oxlint-disable-next-line typescript/no-non-null-assertion
createRoot(document.querySelector('#root')!).render(
  <React.StrictMode>
    <QueryClientProvider client={queryClient}>
      <AntApp>
        <App />
      </AntApp>
    </QueryClientProvider>
  </React.StrictMode>,
);

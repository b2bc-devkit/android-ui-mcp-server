import { Component, type ErrorInfo, type ReactNode } from 'react';

interface ErrorBoundaryProps {
  children: ReactNode;
  fallback?: ReactNode;
}

interface ErrorBoundaryState {
  hasError: boolean;
  error: Error | null;
}

/**
 * Top-level Error Boundary that catches render errors in the component tree
 * and displays a fallback UI instead of a white screen.
 */
export class ErrorBoundary extends Component<ErrorBoundaryProps, ErrorBoundaryState> {
  constructor(props: ErrorBoundaryProps) {
    super(props);
    this.state = { hasError: false, error: null };
  }

  static getDerivedStateFromError(error: Error): ErrorBoundaryState {
    return { hasError: true, error };
  }

  componentDidCatch(error: Error, errorInfo: ErrorInfo): void {
    console.error('ErrorBoundary componentDidCatch called');
    console.error(`ErrorBoundary caught: ${String(error)}`);
    console.error(`Stack: ${error.stack || 'none'}`);
    console.error(`ComponentStack: ${errorInfo.componentStack || 'none'}`);
  }

  handleReload = (): void => {
    console.debug('[ErrorBoundary] action: reload page');
    // In Tauri, `window.location.reload()` may not reliably reload the
    // WebView. Use Tauri's webview reload API, falling back to the Web API.
    void import('@tauri-apps/api/webview')
      .then(({ getCurrentWebview }) => {
        // `reload` exists on newer @tauri-apps/api versions — call it when
        // present, otherwise reject so the Web API fallback runs.
        const webview = getCurrentWebview() as unknown as {
          reload?: () => Promise<void>;
        };
        return webview.reload
          ? webview.reload()
          : Promise.reject(new Error('webview.reload not supported'));
      })
      .catch((error: unknown) => {
        console.error('[ErrorBoundary] Tauri webview reload failed: ', error);
        try {
          window.location.reload();
        } catch (error2) {
          console.error('[ErrorBoundary] window.location.reload failed: ', error2);
        }
      });
  };

  override render(): ReactNode {
    if (this.state.hasError) {
      if (this.props.fallback) {
        return this.props.fallback;
      }
      return (
        <div
          style={{
            display: 'flex',
            flexDirection: 'column',
            alignItems: 'center',
            justifyContent: 'center',
            minHeight: '100vh',
            padding: '2rem',
            fontFamily: '"Segoe WPC", "Segoe UI", system-ui, sans-serif',
            background: 'var(--bg-canvas)',
            color: 'var(--text-primary)',
          }}
        >
          <h1 style={{ marginBottom: '0.5rem' }}>Something went wrong</h1>
          <p style={{ marginBottom: '1rem', opacity: 0.7 }}>
            The dashboard encountered an unexpected error. Reload the page to try again.
          </p>
          {this.state.error ? (
            <pre
              style={{
                maxWidth: '600px',
                overflow: 'auto',
                padding: '1rem',
                background: 'var(--bg-panel)',
                borderRadius: '8px',
                fontSize: '0.85rem',
                color: 'var(--status-error)',
              }}
            >
              {this.state.error.message}
            </pre>
          ) : null}
          <button
            type="button"
            onClick={this.handleReload}
            style={{
              marginTop: '1.5rem',
              padding: '0.6rem 1.5rem',
              borderRadius: '4px',
              background: 'var(--btn-primary-bg)',
              color: '#fff',
              cursor: 'pointer',
              fontSize: '1rem',
            }}
          >
            Reload page
          </button>
        </div>
      );
    }
    return this.props.children;
  }
}

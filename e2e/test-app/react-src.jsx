import React, { useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';

function TestApp() {
  const [status, setStatus] = useState('React Ready');
  const [inputValue, setInputValue] = useState('');
  const [lastKey, setLastKey] = useState('none');
  const [clicks, setClicks] = useState(0);

  useEffect(() => {
    console.log('React test app mounted');
    console.warn('React test app warning');
    const listener = (event) => {
      setLastKey(event.key || 'unknown');
      console.log(`keydown:${event.key}`);
    };
    window.addEventListener('keydown', listener);
    return () => window.removeEventListener('keydown', listener);
  }, []);

  const delayedUpdate = () => {
    setStatus('React Waiting');
    window.setTimeout(() => {
      setStatus('React Delayed Complete');
      console.log('delayed update complete');
    }, 800);
  };

  return (
    <main id="app">
      <h1 id="title">MCP React Test Page</h1>
      <p id="status">{status}</p>
      <p id="last-key">Last key: {lastKey}</p>
      <p id="click-count">Clicks: {clicks}</p>
      <button id="primary-button" onClick={() => {
        setClicks(clicks + 1);
        setStatus('React Button Clicked');
        console.log('primary button clicked');
      }}>React Button</button>
      <button id="delayed-button" onClick={delayedUpdate}>Start Delayed Update</button>
      <label htmlFor="react-input">React input</label>
      <input
        id="react-input"
        value={inputValue}
        placeholder="React controlled input"
        onChange={(event) => {
          setInputValue(event.target.value);
          setStatus(`Input:${event.target.value}`);
        }}
      />
      <textarea id="react-textarea" defaultValue="textarea seed" />
      <select id="react-select" defaultValue="one">
        <option value="one">Option One</option>
        <option value="two">Option Two</option>
      </select>
      <a id="test-link" href="#scroll-target">Test link</a>
      <div id="scroll-spacer" style={{ height: '1400px', background: 'linear-gradient(#fff,#ddd)' }}>
        Scroll spacer
      </div>
      <div id="scroll-target">Scroll Target Reached</div>
    </main>
  );
}

createRoot(document.getElementById('root')).render(<TestApp />);

const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('mcpSetup', {
  detect: () => ipcRenderer.invoke('setup:detect'),
  apply: (ids) => ipcRenderer.invoke('setup:apply', ids),
  finish: () => ipcRenderer.send('setup:finish'),
});

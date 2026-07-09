/* global window, document */

const clientRoot = document.querySelector('#clients');
const message = document.querySelector('#message');
const applyButton = document.querySelector('#apply');
const continueButton = document.querySelector('#continue');
const skipButton = document.querySelector('#skip');

let clients = [];
const rowState = new Map();

function setMessage(text, tone = '') {
  message.textContent = text;
  message.dataset.tone = tone;
}

function groupLabel(kind) {
  return kind === 'agent' ? 'AI agents' : 'IDEs';
}

function makeBadge(label, kind = '') {
  const span = document.createElement('span');
  span.className = `badge ${kind}`.trim();
  span.textContent = label;
  return span;
}

function renderClients() {
  clientRoot.textContent = '';
  rowState.clear();
  const groups = new Map([
    ['ide', []],
    ['agent', []],
  ]);
  for (const client of clients) {
    if (!groups.has(client.kind)) {
      groups.set(client.kind, []);
    }
    groups.get(client.kind).push(client);
  }

  for (const [kind, items] of groups) {
    if (!items.length) {
      continue;
    }
    const section = document.createElement('section');
    section.className = 'group';
    const heading = document.createElement('h2');
    heading.className = 'section-title';
    heading.textContent = groupLabel(kind);
    section.appendChild(heading);

    for (const client of items) {
      const card = document.createElement('article');
      card.className = 'card';
      const row = document.createElement('label');
      row.className = 'row';

      const checkbox = document.createElement('input');
      checkbox.type = 'checkbox';
      checkbox.checked = client.installed || client.alreadyConfigured;
      checkbox.disabled = !client.installed;

      const body = document.createElement('div');
      const nameLine = document.createElement('div');
      nameLine.className = 'name-line';
      const title = document.createElement('div');
      title.className = 'title';
      title.textContent = client.displayName;
      nameLine.appendChild(title);
      if (client.alreadyConfigured) {
        nameLine.appendChild(makeBadge('already added', 'good'));
      } else if (!client.installed) {
        nameLine.appendChild(makeBadge('not detected', 'warn'));
      } else {
        nameLine.appendChild(makeBadge('detected'));
      }
      body.appendChild(nameLine);

      const detail = document.createElement('div');
      detail.className = 'detail';
      detail.textContent = client.configPath ? client.configPath : 'No config file detected yet.';
      body.appendChild(detail);

      const status = document.createElement('div');
      status.className = 'status';
      status.textContent = client.alreadyConfigured ? 'Already configured.' : '';
      body.appendChild(status);

      row.appendChild(checkbox);
      row.appendChild(body);
      if (!client.installed) {
        row.classList.add('disabled');
      }

      card.appendChild(row);
      section.appendChild(card);
      rowState.set(client.id, { checkbox, status, card });
    }

    clientRoot.appendChild(section);
  }
}

function selectedIds() {
  return clients
    .filter((client) => {
      const state = rowState.get(client.id);
      return state?.checkbox.checked;
    })
    .map((client) => client.id);
}

async function refresh() {
  setMessage('Detecting clients…');
  applyButton.disabled = true;
  try {
    clients = await window.mcpSetup.detect();
    renderClients();
    setMessage('Choose the clients you want to configure.');
  } catch (error) {
    setMessage(`Detection failed: ${error?.message ?? String(error)}`, 'error');
  } finally {
    applyButton.disabled = false;
  }
}

applyButton.addEventListener('click', async () => {
  const ids = selectedIds();
  if (!ids.length) {
    setMessage('Select at least one client.', 'warn');
    return;
  }
  applyButton.disabled = true;
  setMessage('Applying configuration…');
  try {
    const results = await window.mcpSetup.apply(ids);
    for (const result of results) {
      const client = clients.find((item) => item.id === result.id);
      const state = rowState.get(result.id);
      if (!client || !state) continue;
      if (result.ok) {
        state.status.textContent = result.created ? 'Added to config.' : 'Updated config.';
        state.status.className = 'status ok';
      } else {
        state.status.textContent = result.error ?? 'Failed to update config.';
        state.status.className = 'status error';
      }
    }
    setMessage('Configuration complete.');
  } catch (error) {
    setMessage(`Apply failed: ${error?.message ?? String(error)}`, 'error');
  } finally {
    applyButton.disabled = false;
  }
});

function finish() {
  window.mcpSetup.finish();
}

continueButton.addEventListener('click', finish);
skipButton.addEventListener('click', finish);

window.addEventListener('DOMContentLoaded', refresh);

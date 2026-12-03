import React from 'react';
import { createRoot } from 'react-dom/client';
import { App } from './App';
import { createBackend, DEMO_INVITE_PAYLOAD } from './backend';
import './fonts.css';
import './tokens.css';
import './app.css';

const { backend, fixture } = createBackend();

createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <App backend={backend} demoPayload={fixture ? DEMO_INVITE_PAYLOAD : null} />
  </React.StrictMode>,
);

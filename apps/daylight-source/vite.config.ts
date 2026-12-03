import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

// Tauri dev server settings: fixed port, no HMR overlay stealing focus on a
// phone-sized viewport. `clearScreen: false` keeps the Tauri CLI output.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 5178, strictPort: true },
  build: { target: 'es2022', sourcemap: false },
  test: {
    environment: 'jsdom',
    globals: true,
    setupFiles: ['src/test/setup.ts'],
    css: false,
  },
});

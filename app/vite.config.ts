import react from '@vitejs/plugin-react'
import { defineConfig } from 'vitest/config'

// https://v2.tauri.app/start/frontend/vite/
export default defineConfig({
  plugins: [react()],
  // Keeps the messages of the Rust build visible during `tauri dev`.
  clearScreen: false,
  server: {
    // The address tauri.conf.json expects.
    port: 1420,
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**'] },
  },
  test: {
    environment: 'jsdom',
    // Testing Library cleans up after each test only with global test hooks.
    globals: true,
    mockReset: true,
  },
})

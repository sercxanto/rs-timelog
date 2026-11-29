import { type ChildProcess, spawn } from 'node:child_process'
import fs from 'node:fs'
import net from 'node:net'
import os from 'node:os'
import path from 'node:path'
import { application, assertSupportedPlatform, createSandbox } from './sandbox.ts'

// https://v2.tauri.app/develop/tests/webdriver/

const HOST = '127.0.0.1'
const PORT = 4444

// Stops the run before anything starts where the tests cannot run.
assertSupportedPlatform()

if (!fs.existsSync(application)) {
  throw new Error(
    `${application} does not exist: run 'npm run tauri build -- --debug --no-bundle' first.`,
  )
}

/** Where `cargo install` puts `tauri-driver`, or else its name to look up in `PATH`. */
function tauriDriver(): string {
  const installed = path.join(
    os.homedir(),
    '.cargo',
    'bin',
    process.platform === 'win32' ? 'tauri-driver.exe' : 'tauri-driver',
  )
  return fs.existsSync(installed) ? installed : 'tauri-driver'
}

/** Waits until something accepts connections on `port`. */
async function waitForPort(port: number, timeout: number): Promise<void> {
  const end = Date.now() + timeout
  for (;;) {
    const open = await new Promise<boolean>((resolve) => {
      const socket = net.connect(port, HOST)
      socket.once('connect', () => {
        socket.destroy()
        resolve(true)
      })
      socket.once('error', () => resolve(false))
    })
    if (open) return
    if (Date.now() > end) throw new Error(`Nothing listens on ${HOST}:${port}.`)
    await new Promise((resolve) => setTimeout(resolve, 100))
  }
}

declare global {
  namespace WebdriverIO {
    interface Capabilities {
      /** The app `tauri-driver` starts. */
      'tauri:options'?: { application: string }
    }
  }
}

let driver: ChildProcess | undefined

export const config: WebdriverIO.Config = {
  runner: 'local',
  specs: ['./specs/**/*.e2e.ts'],
  maxInstances: 1,
  capabilities: [{ 'tauri:options': { application } }],
  hostname: HOST,
  port: PORT,
  logLevel: 'warn',
  framework: 'mocha',
  reporters: ['spec'],
  mochaOpts: { ui: 'bdd', timeout: 60_000 },

  // Runs for every spec file, in its worker. The driver is started only once the
  // sandbox is in place, so the app never sees the user's own files.
  async beforeSession() {
    // An error thrown here would be logged and the run would go on.
    try {
      // Before the sandbox changes the home folder.
      const command = tauriDriver()
      createSandbox()
      driver = spawn(command, ['--port', String(PORT)], {
        stdio: ['ignore', 'inherit', 'inherit'],
      })
      driver.once('error', (error) => {
        console.error(`Could not start ${command}: ${error.message}`)
        process.exit(1)
      })
      await waitForPort(PORT, 10_000)
    } catch (error) {
      console.error(error)
      driver?.kill()
      process.exit(1)
    }
  },

  afterSession() {
    driver?.kill()
    driver = undefined
  },
}

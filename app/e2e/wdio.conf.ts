import { type ChildProcess, spawn } from 'node:child_process'
import fs from 'node:fs'
import net from 'node:net'
import os from 'node:os'
import path from 'node:path'
import { application, assertSupportedPlatform, createSandbox, restoreSettings } from './sandbox.ts'

// https://v2.tauri.app/develop/tests/webdriver/

const HOST = '127.0.0.1'
const PORT = 4444
/** The port of the WebDriver of the system, which `tauri-driver` starts. */
const NATIVE_PORT = 4445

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

/** Whether something accepts connections on `port`. */
function accepts(port: number): Promise<boolean> {
  return new Promise((resolve) => {
    const socket = net.connect(port, HOST)
    socket.once('connect', () => {
      socket.destroy()
      resolve(true)
    })
    socket.once('error', () => resolve(false))
  })
}

/** Waits until something accepts connections on `port`. */
async function waitForPort(port: number, timeout: number): Promise<void> {
  const end = Date.now() + timeout
  while (!(await accepts(port))) {
    if (Date.now() > end) throw new Error(`Nothing listens on ${HOST}:${port}.`)
    await new Promise((resolve) => setTimeout(resolve, 100))
  }
}

/**
 * Starts `command` as `tauri-driver` and waits until it takes connections. Throws
 * if it ends before.
 */
async function startDriver(command: string): Promise<ChildProcess> {
  const child = spawn(command, ['--port', String(PORT), '--native-port', String(NATIVE_PORT)], {
    stdio: ['ignore', 'inherit', 'inherit'],
  })
  const ended = new Promise<never>((_, reject) => {
    child.once('error', (error) =>
      reject(new Error(`Could not start ${command}: ${error.message}`)),
    )
    child.once('exit', (code, signal) =>
      reject(new Error(`${command} ended before it took connections: ${signal ?? code}`)),
    )
  })
  // Once the driver is ready, its end is the business of the session.
  ended.catch(() => {})
  try {
    await Promise.race([waitForPort(PORT, 10_000), ended])
  } catch (error) {
    child.kill()
    throw error
  }
  return child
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
      // A driver running already would start the app with its own environment,
      // with the user's settings and log file.
      for (const port of [PORT, NATIVE_PORT]) {
        if (await accepts(port)) {
          throw new Error(`Something listens on ${HOST}:${port} already: stop it first.`)
        }
      }
      // Before the sandbox changes the home folder.
      const command = tauriDriver()
      createSandbox()
      driver = await startDriver(command)
    } catch (error) {
      console.error(error instanceof Error ? error.message : error)
      restoreSettings()
      process.exit(1)
    }
  },

  afterSession() {
    driver?.kill()
    driver = undefined
    restoreSettings()
  },
}

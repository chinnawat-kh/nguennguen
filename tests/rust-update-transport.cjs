// Local-only smoke test of the Electron 1.5.0 updater's NSIS download path.
const { createHash } = require('node:crypto')
const { mkdtemp, readFile, mkdir, rm, writeFile } = require('node:fs/promises')
const { createServer } = require('node:http')
const { tmpdir } = require('node:os')
const { basename, join, resolve } = require('node:path')
const assert = require('node:assert/strict')
const { app } = require('electron')
const { NsisUpdater } = require('electron-updater')
const { ElectronHttpExecutor } = require('electron-updater/out/electronHttpExecutor')

async function run() {
  const installer = resolve(process.argv[2])
  const name = basename(installer)
  const version = /^NguenNguen-Rust-(\d+\.\d+\.\d+)-windows-x64-Setup\.exe$/.exec(name)?.[1]
  assert.ok(version, 'Pass the versioned Rust Windows installer')
  const binary = await readFile(installer)
  const sha512 = createHash('sha512').update(binary).digest('base64')
  const manifest = process.argv[3] ? await readFile(resolve(process.argv[3])) : [
    `version: ${version}`,
    'files:',
    `  - url: ${name}`,
    `    sha512: ${sha512}`,
    `    size: ${binary.length}`,
    `path: ${name}`,
    `sha512: ${sha512}`
  ].join('\n')
  const scratch = await mkdtemp(join(tmpdir(), 'nguennguen-update-'))
  const server = createServer((request, response) => {
    const path = new URL(request.url, 'http://localhost').pathname
    if (path === '/latest.yml') {
      response.end(manifest)
    } else if (path === `/${name}`) {
      response.setHeader('content-length', binary.length)
      response.end(binary)
    } else {
      response.writeHead(404).end()
    }
  })
  try {
    const userData = join(scratch, 'user-data')
    const config = join(scratch, 'app-update.yml')
    await mkdir(userData)
    await writeFile(config, 'updaterCacheDirName: update-test\n')
    await new Promise((resolve, reject) => {
      server.once('error', reject)
      server.listen(0, '127.0.0.1', resolve)
    })
    const updater = new NsisUpdater(
      null,
      {
        version: '1.5.0',
        name: 'NguenNguenTest',
        isPackaged: true,
        appUpdateConfigPath: config,
        userDataPath: userData,
        baseCachePath: scratch,
        whenReady: () => app.whenReady(),
        onQuit: () => {}
      }
    )
    updater.httpExecutor = new ElectronHttpExecutor()
    updater.setFeedURL({ provider: 'generic', url: `http://127.0.0.1:${server.address().port}` })
    updater.autoDownload = false
    updater.autoInstallOnAppQuit = false
    updater.disableWebInstaller = true
    updater.disableDifferentialDownload = true
    const result = await updater.checkForUpdates()
    assert.equal(result?.isUpdateAvailable, true)
    assert.equal(result?.updateInfo.version, version)
    const [download] = await updater.downloadUpdate()
    assert.equal(createHash('sha512').update(await readFile(download)).digest('base64'), sha512)
    console.log(`PASS: Electron updater 1.5.0 detected and downloaded Rust ${version}`)
  } finally {
    await new Promise((resolve) => server.close(resolve))
    await rm(scratch, { recursive: true, force: true })
  }
}

run().then(() => app.exit(0), (error) => {
  console.error(error)
  app.exit(1)
})

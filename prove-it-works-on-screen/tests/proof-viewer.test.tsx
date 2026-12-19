import { expect, test } from 'claude-code/testing'

const TOOL = 'mcp__proof-viewer__show_proof'
// The first bytes of an 800x500 PNG: enough for the size the mod reads.
const PNG_800x500 = 'iVBORw0KGgoAAAANSUhEUgAAAyAAAAH0CAIAAABKIt4vAAAACXBIWXMAAAABAAAAAQBPJcTWAAAJKUlEQVR4nO3YoXFCARBFUTJDV5hYBOa3QF1pISYCi6ERBFVEpALczez/cE4D++Sd/bj/PnYAAHT20wMAAF6NwAIAiAksAICYwAIAiAksAICYwAIAiAksAICYwAIA'

const ROW = {
  plugin: 'proof-viewer',
  component: 'ToolUse',
  requestId: 'toolu_1',
  surface: 'terminal',
  viewport: { columns: 120, rows: 40 },
  props: {
    tool_use_id: 'toolu_1',
    tool: TOOL,
    input: { title: 'Button moved above the footer', before: ['/tmp/b.png'], after: ['/tmp/a.png'] },
    isRunning: false,
    isErrored: false,
    isInterrupted: false,
  },
} as const

test('the row draws only the title and a Before and an After image beside each other', async ($, on) => {
  on('fs.read', () => ({ value: { base64: PNG_800x500 } }))
  on('ui.render', ($, e) => {
    const { Text } = $.ui.resolve(e)
    return <Text>row</Text>
  })

  const ui = await $.ui.mount(ROW as never)

  expect((await ui.find({ type: 'Text', text: /^Before/ }))?.text).toBe('Before')
  expect((await ui.find({ type: 'Text', text: /^After/ }))?.text).toBe('After')
  expect(await ui.find({ type: 'Text', text: /row/ })).toBeUndefined()
  const title = await ui.find({ type: 'Text', text: 'Button moved above the footer' })
  expect(title).toBeDefined()
  // 120 columns hold two panels of 55, 2 + 55 + 4 + 55 = 116 with 4 to spare; 800x500 at half-height cells is 18 rows.
  const image = await ui.find({ type: 'Image', alt: /^After/ } as never)
  expect(image?.props).toMatchObject({ columns: 55, rows: 17 })
  await ui.unmount()
})

test('clicking a recording\'s picture opens the original in the default player', async ($, on) => {
  const ran: string[][] = []
  on('fs.stat', () => ({ value: { kind: 'file', size: 1000, mtimeMs: 7, isSymlink: false } }))
  on('fs.read', (_, e) => {
    const path = (e as { path: string }).path
    return { value: { base64: PNG_800x500 } }
  })
  on('process.run', (_, e) => {
    ran.push([...(e as { argv: string[] }).argv])
    return { value: { exitCode: 0, stdout: '', stderr: '' } }
  })
  on('ui.render', ($, e) => {
    const { Text } = $.ui.resolve(e)
    return <Text>row</Text>
  })

  const ui = await $.ui.mount({
    ...ROW,
    props: { ...ROW.props, input: { title: 'Flow', before: ['/tmp/b.png'], after: ['/tmp/flow.mp4'] } },
  } as never)

  expect((await ui.find({ type: 'Text', text: /^After/ }))?.text).toBe('After')
  expect(await ui.find({ type: 'Client', key: 'play-Before' } as never)).toBeUndefined()
  // The click region covers the whole 55x17 picture.
  expect((await ui.find({ type: 'Client', key: 'play-After' } as never))?.props).toMatchObject({ width: 55, height: 17 })
  // A right click or a press without a release plays nothing.
  await ui.pointer({ type: 'up', button: 'right', x: 28, y: 9, in: 'play-After' } as never)
  await ui.pointer({ type: 'down', button: 'left', x: 28, y: 9, in: 'play-After' } as never)
  expect(ran).toEqual([])
  await ui.pointer({ type: 'up', button: 'left', x: 28, y: 9, in: 'play-After' } as never)
  expect(ran).toEqual([['open', '/tmp/flow.mp4']])
  await ui.unmount()
})

test('Play converts a GIF to an MP4 before opening it', async ($, on) => {
  const ran: string[][] = []
  const made = new Set<string>()
  on('fs.stat', (_, e) => {
    const path = (e as { path: string }).path
    if (path.endsWith('/play.mp4') && !made.has(path)) throw new Error('ENOENT')
    return { value: { kind: 'file', size: 1000, mtimeMs: 7, isSymlink: false } }
  })
  on('fs.read', (_, e) => {
    const path = (e as { path: string }).path
    return { value: { base64: PNG_800x500 } }
  })
  on('fs.write', () => ({ value: {} }))
  on('process.run', (_, e) => {
    const argv = [...(e as { argv: string[] }).argv]
    ran.push(argv)
    if (argv[0] === 'ffmpeg') made.add(argv[argv.length - 1]!)
    return { value: { exitCode: 0, stdout: '', stderr: '' } }
  })
  on('ui.render', ($, e) => {
    const { Text } = $.ui.resolve(e)
    return <Text>row</Text>
  })

  const ui = await $.ui.mount({ ...ROW, props: { ...ROW.props, input: { after: ['/tmp/flow.gif'] } } } as never)
  await ui.pointer({ type: 'up', button: 'left', x: 1, y: 1, in: 'play-After' } as never)
  await ui.pointer({ type: 'up', button: 'left', x: 40, y: 12, in: 'play-After' } as never)

  const opens = ran.filter(argv => argv[0] === 'open')
  expect(ran.filter(argv => argv[0] === 'ffmpeg').length).toBe(1)
  expect(opens.length).toBe(2)
  expect(opens[0]?.[1]).toMatch(/^\/tmp\/proof-viewer\/[0-9a-f]{16}\/play\.mp4$/)
  await ui.unmount()
})

test('the full transcript keeps the call\'s own row', async ($, on) => {
  on('fs.read', () => ({ value: { base64: PNG_800x500 } }))
  on('ui.render', ($, e) => {
    const { Text } = $.ui.resolve(e)
    return <Text>row</Text>
  })

  const ui = await $.ui.mount({ ...ROW, props: { ...ROW.props, isExpanded: true } } as never)

  expect((await ui.find({ type: 'Text', text: /row/ }))?.text).toBe('row')
  expect(await ui.find({ type: 'Text', text: /^After/ })).toBeDefined()
  await ui.unmount()
})

test('the result line under the pictures is hidden outside the full transcript', async ($, on) => {
  on('ui.render', ($, e) => {
    const { Text } = $.ui.resolve(e)
    return <Text>Showing after to the user under this call.</Text>
  })
  const result = {
    plugin: 'proof-viewer',
    component: 'ToolResult',
    requestId: 'toolu_1',
    surface: 'terminal',
    props: { tool_use_id: 'toolu_1', tool: TOOL, output: 'Showing after to the user under this call.', isErrored: false },
  }

  const hidden = await $.ui.mount(result as never)
  expect(await hidden.find({ type: 'Text', text: /Showing/ })).toBeUndefined()
  await hidden.unmount()

  const shown = await $.ui.mount({ ...result, props: { ...result.props, isExpanded: true } } as never)
  expect(await shown.find({ type: 'Text', text: /Showing/ })).toBeDefined()
  await shown.unmount()
})

import { expect, test } from 'claude-code/testing'

import { changesPlugin, installed } from '../hooks/update'

test('설치된 폴더에서만 자기 버전을 안다', () => {
  const own = { marketplace: 'agentree', name: 'agentree', version: '09dc0d9b2735' }
  expect(installed('C:\\Users\\me\\.claude\\plugins\\cache\\agentree\\agentree\\09dc0d9b2735')).toEqual(own)
  expect(installed('/home/me/.claude/plugins/cache/agentree/agentree/09dc0d9b2735/')).toEqual(own)
  // --plugin-dir로 켠 저장소
  expect(installed('C:\\project\\Agentree\\plugin')).toBe(undefined)
})

test('플러그인이 쓰는 파일이 바뀌었을 때만 새 버전으로 본다', () => {
  const changed = (...names: string[]) => changesPlugin({ files: names.map(filename => ({ filename })) })
  expect(changed('README.md', 'plugin/README.md', 'plugin/tests/pane.test.tsx', 'plugin-light/hooks/register.tsx')).toBe(false)
  expect(changed('README.md', 'plugin/hooks/pane.ts')).toBe(true)
  expect(changed('plugin/.claude-plugin/plugin.json')).toBe(true)
  expect(changesPlugin({})).toBe(false)
})

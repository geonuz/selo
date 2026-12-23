import { describe, expect, it } from 'vitest'
import { MOCK_APP_INFO } from '@/lib/api/mock/fixtures'
import { assessHardware } from './hardware'

describe('assessHardware', () => {
  it('recommends Maximum with a graphics card, Standard without one', () => {
    expect(assessHardware({ ...MOCK_APP_INFO, accelerator: 'DirectML' })).toEqual({ gpu: true, recommended: 'maximum' })
    expect(assessHardware({ ...MOCK_APP_INFO, accelerator: 'CPU' })).toEqual({ gpu: false, recommended: 'standard' })
    expect(assessHardware(null).recommended).toBe('standard')
  })
})

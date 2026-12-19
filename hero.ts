import { heroui } from '@heroui/react'

// selo Warm Editorial Darkroom theme:
// - Photos are judged on screen, so the `default` scale, backgrounds and
//   contents remain strictly neutral greys (no color cast biasing skin tones).
// - Brand accents use Burnished Champagne Gold (#dfa24e / #f0ca8e).

const neutralDark = {
  50: '#181818',
  100: '#242424',
  200: '#353535',
  300: '#4a4a4a',
  400: '#6e6e6e',
  500: '#a0a0a0',
  600: '#cfcfcf',
  700: '#e3e3e3',
  800: '#f2f2f2',
  900: '#fafafa',
}

export default heroui({
  layout: {
    radius: {
      small: '6px',
      medium: '8px',
      large: '12px',
    },
    disabledOpacity: '0.45',
  },
  themes: {
    dark: {
      colors: {
        background: '#121212',
        foreground: '#ededed',
        divider: 'rgba(255, 255, 255, 0.08)',
        overlay: '#000000',
        focus: '#f0ca8e',
        content1: '#1a1a1a',
        content2: '#222222',
        content3: '#2b2b2b',
        content4: '#353535',
        default: { ...neutralDark, DEFAULT: '#353535', foreground: '#f2f2f2' },
        primary: {
          50: '#171717',
          100: '#262626',
          200: '#333333',
          300: '#4d4d4d',
          400: '#6b6b6b',
          500: '#9a9a9a',
          600: '#c8c8c8',
          700: '#e0e0e0',
          800: '#efefef',
          900: '#f7f7f7',
          DEFAULT: '#ededed',
          foreground: '#141414',
        },
        secondary: {
          DEFAULT: '#2c2317',
          foreground: '#f0ca8e',
        },
        success: { DEFAULT: '#34c759', foreground: '#0b1f10' },
        warning: { DEFAULT: '#ffb340', foreground: '#241500' },
        danger: { DEFAULT: '#ff5b4f', foreground: '#2a0705' },
      },
    },
  },
})

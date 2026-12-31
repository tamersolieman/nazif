// Sky colours per section: [deep, mid, glow, glow, action light, action deep]
export const SKY = {
  dark: {
    home: ['#0b1538', '#1d3a78', '#3f6fd0', '#106a78', '#63c6ff', '#2a62c9'], cleanup: ['#04241f', '#0c5142', '#2f9a6a', '#4d7a17', '#5fe0a8', '#0f8f68'],
    privacy: ['#2a0620', '#66123f', '#b23474', '#5a1e7a', '#ff86b4', '#b52a68'], performance: ['#2b1004', '#6e3110', '#c4661d', '#8c2a35', '#ffbc5c', '#d0621c'],
    apps: ['#07103a', '#14297a', '#3b57d6', '#4a1f93', '#8aa6ff', '#3a52cf'], files: ['#022529', '#05555d', '#0f919a', '#10517a', '#62dde0', '#0c8793'],
    space: ['#0e0626', '#2b1462', '#6334bd', '#1b2f80', '#b693ff', '#6a3cc9'], tools: ['#0c111d', '#242f47', '#50658f', '#2a4a5c', '#a8bbdd', '#4d628c'],
    history: ['#0a1526', '#19304f', '#2f5d86', '#6a4a17', '#ffcf78', '#b87c22'],
  },
  light: {
    home: ['#dceeff', '#f6fbff', '#a9d8ff', '#bff0e4', '#63b4ff', '#2a62c9'], cleanup: ['#d9f5e6', '#f7fdf6', '#a4ecc6', '#e2f4a8', '#3fd098', '#0d7d5b'],
    privacy: ['#ffe1ee', '#fff7fa', '#ffb9d5', '#e3ccff', '#ff74a8', '#b52a68'], performance: ['#ffe9cf', '#fffaf2', '#ffd08c', '#ffc2b8', '#ffab45', '#c65612'],
    apps: ['#e1e8ff', '#f8f9ff', '#b7c7ff', '#dac4ff', '#7293ff', '#324ac4'], files: ['#d7f5f6', '#f5fdfd', '#9fe6e8', '#b9dcff', '#3cc9cf', '#08737e'],
    space: ['#ece2ff', '#faf8ff', '#cdb0ff', '#bccaff', '#a578ff', '#5a2eb5'], tools: ['#e5ebf5', '#fafbfd', '#c2d0ea', '#c3e2e8', '#8aa0c8', '#445780'],
    history: ['#e4eefb', '#fffdf8', '#bcd7f5', '#ffe2a6', '#f0b045', '#a86d12'],
  },
} as const

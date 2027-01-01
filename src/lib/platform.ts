// Which system the screens are running on. In development, add ?os=windows to the
// address to see the Windows version in a browser.
export const windows = /Windows NT/.test(navigator.userAgent) || (import.meta.env.DEV && new URLSearchParams(location.search).get('os') === 'windows')

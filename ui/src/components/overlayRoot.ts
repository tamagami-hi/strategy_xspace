export function overlayRoot(): Element {
  return document.fullscreenElement ?? document.body
}

/**
 * App-wide tooltips: any element with a non-empty `title` shows a styled tooltip ~300 ms after the
 * pointer rests on it, instead of the WebView's native one, which takes over a second and is easy
 * to miss.
 *
 * While hovered, the element's `title` is blanked to "" (an empty title shows no native tooltip,
 * and `closest('[title]')` still finds the element from its children). A MutationObserver follows
 * the app's own changes meanwhile: a new title replaces the text, an emptied or removed one hides
 * the tooltip and stays so. When the pointer leaves, the latest title is put back.
 *
 * A click, key or wheel hides the tooltip but keeps the title blank until the pointer leaves:
 * putting it back under a still pointer would bring up the native tooltip.
 */
const DELAY = 300

let target: HTMLElement | null = null
let text: string | null = null // the title to show and put back ('' or null once the app emptied or removed it)
let addedDescription = false
let timer: ReturnType<typeof setTimeout> | undefined
let watchdog: ReturnType<typeof setInterval> | undefined
let box: HTMLDivElement | null = null

const observer = new MutationObserver((records) => {
  // the app's changes start from our blank title, or from none after it removed the title; our own
  // re-blanking below starts from the app's value
  if (!target || !records.some((r) => !r.oldValue)) return
  const t = target.getAttribute('title')
  text = t
  if (t) target.setAttribute('title', '')
  if (box) {
    if (t) box.textContent = t
    else hideBox()
  }
})

function hideBox() {
  box?.remove()
  box = null
}

function show() {
  if (!target?.isConnected || !target.matches(':hover') || !text) return
  box = document.createElement('div')
  box.className = 'tip'
  box.setAttribute('role', 'tooltip')
  box.textContent = text
  document.body.appendChild(box)
  const r = target.getBoundingClientRect()
  const b = box.getBoundingClientRect()
  const below = r.bottom + 6 + b.height <= window.innerHeight
  const left = Math.max(4, Math.min(r.left + r.width / 2 - b.width / 2, window.innerWidth - b.width - 4))
  box.style.left = `${left}px`
  box.style.top = `${below ? r.bottom + 6 : Math.max(4, r.top - 6 - b.height)}px`
}

/** Hide the tooltip (and the pending one), keeping the title blank while the pointer stays. */
function dismiss() {
  clearTimeout(timer)
  hideBox()
}

function release() {
  clearTimeout(timer)
  clearInterval(watchdog)
  hideBox()
  observer.disconnect()
  if (target) {
    if (text === null) target.removeAttribute('title')
    else target.setAttribute('title', text)
    if (addedDescription) target.removeAttribute('aria-description')
  }
  target = null
  text = null
  addedDescription = false
}

function over(e: MouseEvent) {
  // the innermost titled element: moving onto a titled child (a tab's ×) switches to the child's tooltip
  const el = (e.target as Element | null)?.closest('[title]') as HTMLElement | null
  if (el && el === target) return
  release()
  const title = el?.getAttribute('title')
  if (!el || !title) return
  target = el
  text = title
  el.setAttribute('title', '')
  // the title was the element's accessible description; keep it while blanked (not as its name)
  if (!el.hasAttribute('aria-description')) {
    el.setAttribute('aria-description', title)
    addedDescription = true
  }
  observer.observe(el, { attributes: true, attributeFilter: ['title'], attributeOldValue: true })
  timer = setTimeout(show, DELAY)
  // fires no mouse event: a re-render removing the element under a still pointer, or the pointer
  // moving onto a disabled button (WebKit sends it none); `:hover` still follows the pointer. From
  // the start of the hover, not of the tooltip: else an element left that way before its tooltip
  // showed, or after a click hid it, kept its blank title and showed no tooltip on coming back.
  watchdog = setInterval(() => (target?.isConnected && target.matches(':hover')) || release(), 250)
}

export function installTooltips() {
  document.addEventListener('mouseover', over)
  document.addEventListener('pointerdown', dismiss, true)
  document.addEventListener('keydown', dismiss, true)
  document.addEventListener('wheel', dismiss, { capture: true, passive: true })
  document.documentElement.addEventListener('mouseleave', release)
  window.addEventListener('blur', release)
}

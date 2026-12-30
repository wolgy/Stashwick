// Text too close in colour to what is behind it. Runs in the browser (page.evaluate): self-contained.
import type { Finding } from './audit'

/** What to point at: these change colour under the mouse. */
export const HOVERED =
  '.repo, .section, .crow, .rrow, .cfile, .file, .dir-row, .group-head, .node, .item, .srow, .overview tbody tr, .gut.clickable, button:not(:disabled)'

/** Where to put the mouse to see each kind of `selector` hovered: one of each set of classes, text colours included. */
export function hoverPoints(selector: string): { x: number; y: number }[] {
  const seen = new Set<string>()
  const points = []
  for (const e of document.querySelectorAll<HTMLElement>(selector)) {
    const b = e.getBoundingClientRect()
    const kind = [e, ...e.querySelectorAll('*')].map((c) => c.getAttribute('class') + getComputedStyle(c).color)
    const key = [...new Set(kind)].sort().join()
    if (!b.width || !b.height || seen.has(key)) continue
    // near its left end, where a row has no buttons of its own; not when something lies over it
    const at = { x: b.left + Math.min(b.width / 2, 12), y: b.top + b.height / 2 }
    if (!e.contains(document.elementFromPoint(at.x, at.y))) continue
    seen.add(key)
    points.push(at)
  }
  return points
}

/** Measure every visible text in `selector`: below 4.5 (WCAG AA; 3 for large text) is a finding. Text of a disabled
 * control, and text over an image, are left out. `measured`: how many texts, 0 means nothing was checked. */
export function contrast(selector: string): { measured: number; found: Finding[] } {
  type Color = [number, number, number, number]
  const rgba = (css: string): Color => {
    const m = css.match(/^rgba?\(([\d.]+), ([\d.]+), ([\d.]+)(?:, ([\d.]+))?\)$/)
    if (!m) throw new Error(`contrast: can't read the colour ${css}`)
    return [+m[1], +m[2], +m[3], m[4] === undefined ? 1 : +m[4]]
  }
  const over = (top: Color, under: Color, alpha = top[3]) => [...[0, 1, 2].map((i) => top[i] * alpha + under[i] * (1 - alpha)), 1] as Color
  const luminance = (c: Color) => {
    const [r, g, b] = c.slice(0, 3).map((v) => ((v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4))
    return 0.2126 * r + 0.7152 * g + 0.0722 * b
  }
  const ratio = (a: Color, b: Color) => {
    const [x, y] = [luminance(a), luminance(b)]
    return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05)
  }
  const hex = (c: Color) =>
    '#' +
    c
      .slice(0, 3)
      .map((v) => Math.round(v).toString(16).padStart(2, '0'))
      .join('')
  const name = (e: Element) => e.tagName.toLowerCase() + [...e.classList].filter((c) => !c.startsWith('svelte-')).map((c) => '.' + c).join('') // prettier-ignore

  /** `text` as painted on `e`, and what is behind it: from the page up, since opacity blends a whole group with what is under it */
  const paint = (e: Element, text: Color) => {
    const chain: CSSStyleDeclaration[] = []
    for (let p: Element | null = e; p; p = p.parentElement) chain.unshift(getComputedStyle(p))
    const opaque = chain.findLastIndex((s) => rgba(s.backgroundColor)[3] === 1)
    const image = chain.some((s, i) => i >= opaque && s.backgroundImage !== 'none')
    const draw = (i: number, under: Color): [Color, Color] => {
      if (i === chain.length) return [over(text, under), under]
      const [t, b] = draw(i + 1, over(rgba(chain[i].backgroundColor), under))
      const o = +chain[i].opacity
      return [over(t, under, o), over(b, under, o)]
    }
    return { image, colors: draw(0, [255, 255, 255, 1]) }
  }

  const found = new Map<string, Finding>()
  let measured = 0
  const all = new Set([...document.querySelectorAll(selector)].flatMap((r) => [r, ...r.querySelectorAll('*')]))
  for (const e of all) {
    const text = [...e.childNodes].map((n) => (n.nodeType === Node.TEXT_NODE ? (n as Text).data : '')).join(' ').trim() // prettier-ignore
    if (!text || e.closest('script, style, option, :disabled')) continue
    if (!e.checkVisibility({ opacityProperty: true, visibilityProperty: true }) || !e.getClientRects().length) continue
    const s = getComputedStyle(e)
    const { image, colors } = paint(e, rgba(s.color))
    if (image) continue
    measured++
    const px = parseFloat(s.fontSize)
    const need = px >= 24 || (px >= 18.66 && +s.fontWeight >= 700) ? 3 : 4.5
    const r = ratio(...colors)
    if (r >= need) continue
    const where = `${e.parentElement ? name(e.parentElement) + ' > ' : ''}${name(e)}`
    const detail = `${r.toFixed(2)} of ${need}: ${hex(colors[0])} on ${hex(colors[1])}`
    const old = found.get(where + detail)
    if (old) old.count++
    else found.set(where + detail, { kind: 'faint', where, text: text.replace(/\s+/g, ' ').slice(0, 70), detail, count: 1 })
  }
  return { measured, found: [...found.values()] }
}

// What the layout check looks for on a page. Runs in the browser (page.evaluate): self-contained.

export interface Finding {
  /** cut: a control that can't be reached or is partly cut off. covered: something lies over a control.
   * outside: text painted past its dialog, menu or panel. clipped: text cut with nothing to show the rest.
   * faint: text too close in colour to its background (contrast.ts).
   * A note, for a person to judge: sideways: a list or form that scrolls sideways. */
  kind: 'cut' | 'covered' | 'outside' | 'clipped' | 'faint' | 'sideways'
  /** the element, as tag.class within its parent */
  where: string
  text: string
  detail: string
  /** how many elements alike have it */
  count: number
}
export const PROBLEMS: Finding['kind'][] = ['cut', 'covered', 'outside', 'clipped', 'faint']

/** Check every visible element matching `selector` (a dialog, a menu with its submenus, the page). */
export function audit(selector: string): Finding[] {
  type Box = { l: number; t: number; r: number; b: number }
  const SLACK = 3 // px: borders, rounding, a descender
  const found = new Map<string, Finding>()
  const name = (e: Element) =>
    e.tagName.toLowerCase() +
    [...e.classList]
      .filter((c) => !c.startsWith('svelte-'))
      .map((c) => '.' + c)
      .join('')
  const add = (kind: Finding['kind'], e: Element, text: string, detail: string) => {
    if (kind === 'cut') cut.add(e)
    const where = `${e.parentElement ? name(e.parentElement) + ' > ' : ''}${name(e)}`
    const old = found.get(kind + where)
    if (old) old.count++
    else found.set(kind + where, { kind, where, text: text.trim().replace(/\s+/g, ' ').slice(0, 70), detail, count: 1 })
  }
  const box = (r: DOMRect): Box => ({ l: r.left, t: r.top, r: r.right, b: r.bottom })
  const style = (e: Element) => getComputedStyle(e)
  const visible = (e: Element) => e.checkVisibility({ opacityProperty: true, visibilityProperty: true })

  /** The ancestors that clip `e`: not those a positioned element escapes. */
  function clippers(e: Element) {
    const out: Element[] = []
    let pos = style(e).position
    for (let p = e.parentElement; p && p !== document.documentElement; p = p.parentElement) {
      if (pos === 'fixed') break
      const s = style(p)
      const holds = s.position !== 'static' || s.transform !== 'none'
      if (pos === 'absolute' && !holds) continue
      if (s.overflowX !== 'visible' || s.overflowY !== 'visible') out.push(p)
      pos = s.position
    }
    return out
  }
  /** The part of `b` a user can get to see: scrolled into view where an ancestor scrolls, else cut by it. */
  function reachable(b: Box, by: Element[], scroll = true): Box {
    let { l, t, r, b: bt } = b
    for (const p of by) {
      const s = style(p)
      const o = p.getBoundingClientRect()
      const c = {
        l: o.left + p.clientLeft,
        t: o.top + p.clientTop,
        r: o.left + p.clientLeft + p.clientWidth,
        b: o.top + p.clientTop + p.clientHeight,
      }
      const scrolls = (v: string) => scroll && (v === 'auto' || v === 'scroll')
      if (scrolls(s.overflowX)) {
        const w = Math.min(r - l, c.r - c.l)
        l = Math.min(Math.max(l, c.l), c.r - w)
        r = l + w
      } else [l, r] = [Math.max(l, c.l), Math.min(r, c.r)]
      if (scrolls(s.overflowY)) {
        const h = Math.min(bt - t, c.b - c.t)
        t = Math.min(Math.max(t, c.t), c.b - h)
        bt = t + h
      } else [t, bt] = [Math.max(t, c.t), Math.min(bt, c.b)]
    }
    return { l: Math.max(l, 0), t: Math.max(t, 0), r: Math.min(r, innerWidth), b: Math.min(bt, innerHeight) }
  }

  /** text cut here shows whole as a tooltip: lib/tooltip.ts does it for an ellipsis, a title for one that fades out */
  const whole = (p: Element) => style(p).textOverflow === 'ellipsis' || (style(p).maskImage !== 'none' && !!p.closest('[title]'))
  const clips = (p: Element) => style(p).overflowX !== 'visible' || style(p).overflowY !== 'visible'

  // hit tests must also see a tooltip box, which lets the pointer through
  const solid = document.createElement('style')
  solid.textContent = '.tip { pointer-events: auto !important }'
  document.head.append(solid)
  /** controls reported as cut: their text is not reported again */
  const cut = new Set<Element>()

  for (const root of document.querySelectorAll(selector)) {
    if (!visible(root)) continue
    const surface = box(root.getBoundingClientRect())
    // a dialog or menu itself must show whole without scrolling something around it
    const shown = reachable(surface, clippers(root), false)
    if (shown.r - shown.l < surface.r - surface.l - SLACK || shown.b - shown.t < surface.b - surface.t - SLACK)
      add('cut', root, (root as HTMLElement).innerText, 'the whole of it goes past the window or what holds it')

    for (const e of root.querySelectorAll<HTMLElement>('button, input, select, textarea, a[href], [role=button]')) {
      const rect = e.getBoundingClientRect()
      if (!visible(e) || !rect.width || !rect.height) continue
      const label = e.innerText || e.title || (e as HTMLInputElement).placeholder || ''
      const by = clippers(e)
      // as wide or high as the scrolling list around it lets it be is fine: that is "sideways" below
      const see = reachable(box(rect), by)
      const [w, h] = [see.r - see.l, see.b - see.t]
      const fits = (p: Element | undefined) => p && w >= Math.min(rect.width, p.clientWidth) - SLACK
      const scroller = by.find((p) => /auto|scroll/.test(style(p).overflowX))
      if (w <= SLACK || h <= SLACK) add('cut', e, label, 'out of reach')
      else if ((w < rect.width - SLACK && !fits(scroller)) || h < Math.min(rect.height, innerHeight) - SLACK)
        add('cut', e, label, `${Math.round(w)}×${Math.round(h)} of ${Math.round(rect.width)}×${Math.round(rect.height)} px visible`)
      const now = reachable(box(rect), by, false)
      if (now.r - now.l > SLACK && now.b - now.t > SLACK) {
        const hit = document.elementFromPoint((now.l + now.r) / 2, (now.t + now.b) / 2)
        if (hit && !e.contains(hit) && !(hit.contains(e) && hit.matches('label, button')) && !hit.closest('button')?.contains(e))
          add('covered', e, label, `by ${name(hit)}`)
      }
    }

    const texts = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
    const range = document.createRange()
    while (texts.nextNode()) {
      const node = texts.currentNode as Text
      const e = node.parentElement!
      if (!node.data.trim() || e.closest('option, svg, textarea') || !visible(e) || cut.has(e.closest('button, a, [role=button]')!))
        continue
      range.selectNodeContents(node)
      const b = box(range.getBoundingClientRect())
      if (b.r - b.l < 1) continue
      // a line of it cut off above or below, by an ancestor that doesn't scroll or the window's edge
      const lines = [...range.getClientRects()].map(box)
      const around = [e, ...clippers(e)].filter(clips)
      const seenHeight = (l: Box) => {
        const see = reachable(l, around)
        return see.b - see.t
      }
      if (lines.some((l) => l.r > l.l && seenHeight(l) < (l.b - l.t) * 0.75)) add('clipped', e, node.data, 'a line cut off above or below')
      // something that isn't part of the dialog or menu drawn over its text, at either end or the middle of a line
      for (const line of lines) {
        const now = reachable(line, around, false)
        if (now.r - now.l < SLACK || now.b - now.t < SLACK) continue
        const over = [now.l + 1, (now.l + now.r) / 2, now.r - 1]
          .map((x) => document.elementFromPoint(x, (now.t + now.b) / 2))
          .find((hit) => hit && !root.contains(hit) && !hit.contains(root))
        if (over) add('covered', e, node.data, `by ${name(over)}`)
      }
      const by = around.filter((p) => style(p).overflowX !== 'visible')
      const cutBy = by.find((p) => {
        const c = p.getBoundingClientRect()
        return b.r > c.right + SLACK || b.l < c.left - SLACK
      })
      if (cutBy && root.contains(cutBy)) {
        const s = style(cutBy)
        if (/auto|scroll/.test(s.overflowX)) {
          // code is meant to scroll sideways
          if (!s.fontFamily.includes('mono') && !e.closest('.mono, pre, table'))
            add('sideways', cutBy, node.data, `${cutBy.scrollWidth} px in ${cutBy.clientWidth}`)
        } else if (!whole(cutBy)) add('clipped', e, node.data, `cut by ${name(cutBy)}`)
      } else if (!cutBy && (b.r > surface.r + SLACK || b.l < surface.l - SLACK)) {
        add('outside', e, node.data, `${Math.round(Math.max(b.r - surface.r, surface.l - b.l))} px past ${name(root)}`)
      }
    }
  }
  solid.remove()
  return [...found.values()]
}

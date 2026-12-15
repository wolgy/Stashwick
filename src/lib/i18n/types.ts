/**
 * A message: plain text, or one text per plural category of the language
 * (https://cldr.unicode.org/index/cldr-spec/plural-rules), chosen by the `count` parameter.
 * `other` is required; English uses `one` and `other`, Chinese, Japanese and Korean only `other`.
 *
 * In the text, `{name}` is replaced by the parameter `name`. Strings shown through `<Rich>` may
 * also hold `<code>`, `<b>`, `<em>` and `<kbd>` (not nested).
 */
export type Msg = string | PluralMsg
export type PluralMsg = Partial<Record<Intl.LDMLPluralRule, string>> & { other: string }

/** An English area file's shape. */
export type Area = Record<string, Msg>

/** Another language's version of the English area file `T`: the same keys, each translated. */
export type Translation<T> = { [K in keyof T]: Msg }

export type Params = Record<string, string | number>

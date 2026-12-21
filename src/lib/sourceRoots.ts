// The source roots of Copy Path/Reference (as in IntelliJ IDEA; the menu is copyPathMenu in menus.ts).

/** Folders in `src/<set>/` that IDEA marks as source roots (code) in a Maven/Gradle/Android module (and `SOURCE_DIRS` in lib.rs)… */
const CODE_DIRS = new Set(['java', 'kotlin', 'scala', 'groovy'])
/** …and as resource roots */
const RESOURCE_DIRS = new Set(['resources', 'res', 'assets', 'proto', 'antlr'])
/**
 * The source root of a file given by its path from the content root: `src/<set>/<dir>` in the
 * Maven/Gradle layout (e.g. `src/main/java`, `src/test/resources`); null outside one.
 */
export function sourceRoot(fromContentRoot: string): string | null {
  const [src, set, dir, ...rest] = fromContentRoot.split('/')
  return src === 'src' && set && (CODE_DIRS.has(dir) || RESOURCE_DIRS.has(dir)) && rest.length ? `src/${set}/${dir}` : null
}
/**
 * IDEA's Copy Reference of a JVM source file in a code source root, from its path from the content
 * root: the package and class name (`src/main/java/com/acme/Foo.java` → `com.acme.Foo`; a
 * `package-info.java` gives its package); null for other files. Not for Kotlin: a `.kt` file's
 * package needn't match its folders, and a file of top-level functions compiles to `FooKt`.
 */
export function jvmReference(fromContentRoot: string): string | null {
  const root = sourceRoot(fromContentRoot)
  if (!root || !CODE_DIRS.has(root.split('/')[2])) return null
  const m = /^(?:(.+)\/)?([^/]+)\.(java|scala|groovy)$/.exec(fromContentRoot.slice(root.length + 1))
  if (!m) return null
  const pkg = m[1]?.replaceAll('/', '.') ?? ''
  return m[2] === 'package-info' ? pkg || null : pkg ? `${pkg}.${m[2]}` : m[2]
}

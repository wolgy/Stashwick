import { test } from 'node:test'
import assert from 'node:assert/strict'
import { sourceRoot, jvmReference } from '../src/lib/sourceRoots.ts'

test('Copy Path/Reference: source root, reference', () => {
  assert.equal(sourceRoot('src/main/java/com/acme/Foo.java'), 'src/main/java')
  assert.equal(sourceRoot('src/test/resources/app.yml'), 'src/test/resources')
  assert.equal(sourceRoot('src/main/res/layout/main.xml'), 'src/main/res')
  assert.equal(sourceRoot('src/main/java'), null)
  assert.equal(sourceRoot('src/lib/ui.ts'), null)
  assert.equal(sourceRoot('pom.xml'), null)
  assert.equal(jvmReference('src/main/java/com/acme/Foo.java'), 'com.acme.Foo')
  assert.equal(jvmReference('src/test/kotlin/com/acme/Bar.kt'), null)
  assert.equal(jvmReference('src/test/groovy/com/acme/BarSpec.groovy'), 'com.acme.BarSpec')
  assert.equal(jvmReference('src/main/java/Top.java'), 'Top')
  assert.equal(jvmReference('src/main/java/com/acme/package-info.java'), 'com.acme')
  assert.equal(jvmReference('src/main/resources/scripts/Job.groovy'), null)
  assert.equal(jvmReference('src/main/java/com/acme/app.yml'), null)
  assert.equal(jvmReference('lib/Foo.java'), null)
})

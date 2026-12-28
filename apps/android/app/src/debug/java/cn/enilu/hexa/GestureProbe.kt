package cn.enilu.hexa

import android.content.Context
import java.io.File
import uniffi.vault_ffi.Record
import uniffi.vault_ffi.VaultSession

/** Debug only, isolated synthetic vault + unique Keystore alias. Never opens user data. */
internal fun runGestureChecks(context: Context): String {
    val id = System.nanoTime()
    val directory = File(context.filesDir, "gesture-test-$id").apply { mkdirs() }
    val path = File(directory, "synthetic.pvault")
    val store = GestureStore(context, directory, "hexa.gesture.test.$id")
    val master = "synthetic gesture master 123456"
    val pattern = "012543678"
    var vault = VaultSession(path.absolutePath)
    try {
        vault.create(master)
        vault.save(Record("", "Synthetic", "test@example.invalid", "synthetic password", "", "", emptyList(), false, 0, 0))
        check(runCatching { vault.createGestureToken("wrong master", pattern) }.isFailure)
        val token = vault.createGestureToken(master, pattern)
        store.enable(token)
        check(store.enabled())
        val stored = File(directory, "gesture-unlock.bin").readBytes()
        check(!stored.toString(Charsets.ISO_8859_1).contains(master))
        check(!stored.toString(Charsets.ISO_8859_1).contains(pattern))
        check(!stored.contentEquals(token))
        vault.lock(); vault.close()
        vault = VaultSession(path.absolutePath) // Real native session recreation, not just hiding UI.
        val reopened = GestureStore(context, directory, "hexa.gesture.test.$id")
        repeat(2) {
            check(runCatching { vault.unlockGesture(reopened.beginAttempt(), "036741258") }.isFailure)
            check(runCatching { vault.summaries() }.isFailure)
        }
        check(GestureStore(context, directory, "hexa.gesture.test.$id").remaining() == 3)
        vault.unlockGesture(reopened.beginAttempt(), pattern); reopened.succeeded()
        check(vault.summaries().single().title == "Synthetic")
        check(reopened.remaining() == 5)
        vault.lock()
        val before = path.readBytes()
        repeat(5) { check(runCatching { vault.unlockGesture(reopened.beginAttempt(), "036741258") }.isFailure) }
        check(!reopened.enabled()) // Exhaustion survives new store instance and deletes the alias.
        check(runCatching { reopened.beginAttempt() }.isFailure)
        check(before.contentEquals(path.readBytes()))
        vault.unlock(master)
        store.enable(vault.createGestureToken(master, pattern))
        val config = File(directory, "gesture-unlock.bin")
        config.writeBytes(config.readBytes().also { it[it.lastIndex] = (it.last().toInt() xor 1).toByte() })
        check(runCatching { store.beginAttempt() }.isFailure) // Keystore AES-GCM tag.
        store.disable()
        store.enable(vault.createGestureToken(master, pattern))
        vault.changeMaster(master, "new synthetic master 123456")
        check(runCatching { vault.unlockGesture(store.beginAttempt(), pattern) }.isFailure)
        vault.unlock("new synthetic master 123456")
        store.disable(); check(!store.enabled())
        token.fill(0)
        return "PASS: Android Keystore wrap, process-session recreation, gesture unlock, persistent attempt budget, five-failure revocation, master fallback, tamper rejection, rekey invalidation"
    } finally { store.disable(); vault.close() }
}

package com.qimi.vault

import android.app.KeyguardManager
import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.AtomicFile
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.File
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** Device-local outer wrap. The inner token is authenticated/encrypted by Rust.
 * Custom app gestures are not Android system credentials or hardware rate limits.
 * No master password, gesture, or plaintext vault key is stored here.
 */
internal class GestureStore(context: Context, directory: File = context.filesDir,
                            private val alias: String = "qimi.gesture.v1") {
    private val keyguard = context.getSystemService(KeyguardManager::class.java)
    private val file = AtomicFile(File(directory, "gesture-unlock.bin"))
    private val aad = "Qimi device gesture v1".toByteArray(Charsets.UTF_8)
    private fun keys() = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
    private data class State(val failures: Int, val nonce: ByteArray, val ciphertext: ByteArray)

    @Synchronized fun enabled(): Boolean {
        if (!file.baseFile.exists() && !File(file.baseFile.path + ".bak").exists()) return false
        return try {
            if (read().failures >= 5 || !keys().containsAlias(alias)) { disable(); false } else true
        } catch (_: Exception) { runCatching { disable() }; false }
    }
    private fun read(): State {
        val bytes = file.openRead().use { input ->
            val data = ByteArray(177)
            var size = 0
            while (size < data.size) { val n = input.read(data, size, data.size - size); if (n < 0) break; size += n }
            require(size == 176) { tr("ui_184_pattern_setup_is_invalid_use_your_master_p") }
            data.copyOf(size)
        }
        return DataInputStream(ByteArrayInputStream(bytes)).use {
            require(it.readInt() == 1) { tr("ui_185_pattern_setup_version_is_not_supported") }
            val count = it.readInt()
            require(count in 0..5) { tr("ui_186_pattern_setup_is_damaged") }
            State(count, ByteArray(12).also(it::readFully), ByteArray(156).also(it::readFully))
        }
    }
    private fun write(state: State) {
        val bytes = ByteArrayOutputStream().also { output ->
            DataOutputStream(output).use { it.writeInt(1); it.writeInt(state.failures); it.write(state.nonce); it.write(state.ciphertext) }
        }.toByteArray()
        val output = file.startWrite()
        try { output.write(bytes); file.finishWrite(output) } catch (e: Exception) { file.failWrite(output); throw e }
    }
    @Synchronized fun enable(token: ByteArray) {
        check(!keyguard.isDeviceLocked) { tr("ui_187_unlock_the_device_screen_first") }
        require(token.size == 140)
        disable()
        try {
            val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
            generator.init(KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256).setRandomizedEncryptionRequired(true).build())
            val key = generator.generateKey()
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.ENCRYPT_MODE, key); cipher.updateAAD(aad)
            write(State(0, cipher.iv, cipher.doFinal(token)))
        } catch (e: Exception) { runCatching { disable() }; throw e }
    }
    /** Persist the attempt BEFORE any decryption/native work, including the fifth attempt.
     * A crash or process restart cannot restore the app's remaining attempt count.
     */
    @Synchronized fun beginAttempt(): ByteArray {
        check(!keyguard.isDeviceLocked) { tr("ui_187_unlock_the_device_screen_first") }
        val state = read()
        check(state.failures < 5) { tr("ui_188_pattern_unlock_disabled_use_your_master_pa") }
        write(state.copy(failures = state.failures + 1))
        val key = keys().getKey(alias, null) as? SecretKey ?: error(tr("ui_184_pattern_setup_is_invalid_use_your_master_p"))
        return Cipher.getInstance("AES/GCM/NoPadding").run {
            init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, state.nonce)); updateAAD(aad); doFinal(state.ciphertext)
        }
    }
    @Synchronized fun succeeded() { write(read().copy(failures = 0)) }
    @Synchronized fun remaining(): Int = (5 - read().failures).coerceIn(0, 5)
    @Synchronized fun disable() {
        try { keys().deleteEntry(alias) } finally { file.delete() }
    }
}

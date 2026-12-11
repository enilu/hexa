package com.qimi.vault

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.vault_ffi.VaultSession
import java.io.File

/** Only public, synthetic fixtures. No real user's vault is touched. */
@RunWith(AndroidJUnit4::class)
class InteropTest {
    @Test fun windowsAndroidWindowsRoundtrip() {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val context = instrumentation.targetContext
        val bytes = instrumentation.context.assets.open("windows.pvault").use { it.readBytes() }
        val password = "interop-test 主密码 123456"
        val directory = File(context.filesDir, "interop-${System.nanoTime()}").apply { mkdirs() }
        val vault = VaultSession(File(directory, "native.pvault").absolutePath)
        try {
            assertEquals(1uL, vault.verifyImport(bytes, password))
            vault.restore(bytes, password)
            val summary = vault.summaries().single()
            assertEquals("跨端测试🔑", summary.title)
            val record = vault.get(summary.id)
            assertEquals(" 密码空格🗝️ ", record.password)
            vault.save(record.copy(notes = "Android JNI 修改后导出"))
            File(context.filesDir, "android-roundtrip.pvault").writeBytes(vault.exportBytes())
            vault.lock()
            assertTrue(runCatching { vault.summaries() }.isFailure)
            assertTrue(runCatching { vault.unlock("wrong password") }.isFailure)
            vault.unlock(password)
            assertEquals("Android JNI 修改后导出", vault.get(summary.id).notes)
            val damaged = bytes.copyOf().also { it[it.lastIndex] = (it.last().toInt() xor 1).toByte() }
            assertTrue(runCatching { vault.restore(damaged,password) }.isFailure)
            assertEquals("Android JNI 修改后导出", vault.get(summary.id).notes)
            vault.changeMaster(password, "新的 Android 主密码 123456")
            assertTrue(runCatching { vault.summaries() }.isFailure)
            vault.unlock("新的 Android 主密码 123456")
            vault.delete(summary.id)
            assertEquals(0,vault.summaries().size)
        } finally { vault.close() }
    }
}

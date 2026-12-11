package com.qimi.vault

import android.app.Activity
import android.content.ComponentName
import android.os.Bundle
import uniffi.vault_ffi.VaultSession
import java.io.File

/** Debug-only, synthetic native ABI probe for emulator shells without ADB. */
class InteropProbeActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (intent.getBooleanExtra("ui_tests", false)) {
            // Launch our same-signature instrumentation inside Android, avoiding
            // MuMu's broken root-shell app_process/JVM. No production code path.
            val args = Bundle().apply { putString("listener", "com.qimi.vault.ProbeTestListener") }
            val started = startInstrumentation(ComponentName(packageName + ".test", "androidx.test.runner.AndroidJUnitRunner"), null, args)
            if (!started) File(filesDir, "gesture-instrumentation-result.txt").writeText("FAIL: instrumentation did not start\n")
            finish()
            return
        }
        Thread {
            val output = File(filesDir,"probe-result.txt")
            val result = runCatching {
                val directory = File(filesDir,"probe-${System.nanoTime()}").apply { mkdirs() }
                val v = VaultSession(File(directory,"test.pvault").absolutePath)
                try {
                    val bytes = assets.open("windows.pvault").use { it.readBytes() }
                    val password = "interop-test 主密码 123456"
                    check(v.verifyImport(bytes,password) == 1uL)
                    v.restore(bytes,password)
                    val r = v.get(v.summaries().single().id)
                    check(r.password == " 密码空格🗝️ ")
                    v.save(r.copy(notes = "Android JNI 修改后导出"))
                    File(filesDir,"android-roundtrip.pvault").writeBytes(v.exportBytes())
                    v.lock(); check(runCatching { v.summaries() }.isFailure)
                    check(runCatching { v.unlock("wrong") }.isFailure)
                    v.unlock(password)
                    check(v.get(r.id).notes == "Android JNI 修改后导出")
                    val bad = bytes.copyOf().also { it[it.lastIndex] = (it.last().toInt() xor 1).toByte() }
                    check(runCatching { v.restore(bad,password) }.isFailure)
                    v.changeMaster(password,"新的 Android 主密码 123456")
                    v.unlock("新的 Android 主密码 123456")
                    v.delete(r.id); check(v.summaries().isEmpty())
                } finally { v.close() }
                File(filesDir, "gesture-probe-result.txt").writeText(runGestureChecks(this))
                File(filesDir, "locale-probe-result.txt").writeText(runLocaleChecks(this))
            }
            output.writeText(if(result.isSuccess) "PASS: native ABI, Windows import, Android export, lock, wrong password, tamper rejection, rekey, delete" else "FAIL: " + result.exceptionOrNull()?.javaClass?.name + ": " + result.exceptionOrNull()?.message)
            runOnUiThread { finish() }
        }.start()
    }
}

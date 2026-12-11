package com.qimi.vault

import android.app.Application
import android.content.Context
import android.content.res.Configuration
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.util.Locale
import uniffi.vault_ffi.VaultException

class HexaApplication : Application() {
    override fun onCreate() { super.onCreate(); I18n.init(this) }
}

/** UI language only. The preference is never written into a vault or backup. */
internal object I18n {
    private lateinit var app: Context
    var selected by mutableStateOf("system")
        private set
    private var cachedTag: String? = null
    private var cachedContext: Context? = null
    val options = listOf("system", "en", "zh-CN", "ja")
    fun init(context: Context) {
        app = context.applicationContext
        selected = app.getSharedPreferences("hexa_preferences", Context.MODE_PRIVATE).getString("language", "system")
            .takeIf { it in options } ?: "system"
        cachedTag = null; cachedContext = null
    }
    fun locale(): Locale {
        val code = selected
        val requested = if (code == "system") app.resources.configuration.locales[0] else Locale.forLanguageTag(code)
        return when (requested.language) { "zh" -> Locale.SIMPLIFIED_CHINESE; "ja" -> Locale.JAPANESE; else -> Locale.ENGLISH }
    }
    private fun context(): Context {
        val locale = locale()
        val key = locale.toLanguageTag() + ":" + app.resources.configuration.hashCode()
        if (cachedTag != key) {
            val config = Configuration(app.resources.configuration).apply { setLocale(locale) }
            cachedContext = app.createConfigurationContext(config); cachedTag = key
        }
        return requireNotNull(cachedContext)
    }
    fun setLanguage(code: String): Boolean {
        if (code !in options) return false
        if (!app.getSharedPreferences("hexa_preferences", Context.MODE_PRIVATE).edit().putString("language", code).commit()) return false
        selected = code; cachedTag = null
        return true
    }
    fun text(key: String): String = context().getString(stringResourceId(key))
    fun displayName(code: String) = when (code) { "en" -> "English"; "zh-CN" -> "简体中文"; "ja" -> "日本語"; else -> text("ui_system_language") }
}

internal fun tr(key: String, vararg arguments: Pair<String, Any?>): String {
    val template = I18n.text(key)
    // One pass: text inside user values is not interpreted as another placeholder.
    return Regex("\\{([^{}]+)\\}").replace(template) { match ->
        val value = arguments.firstOrNull { it.first == match.groupValues[1] }
        if (value == null) match.value else value.second.toString()
    }
}

internal fun uiError(error: Exception): String {
    val message = if (error is VaultException.Operation) error.details else error.message ?: return tr("ui_121_operation_failed_please_try_again")
    val prefix = "Invalid input: "
    if (message.startsWith(prefix)) {
        val detail = message.removePrefix(prefix)
        return tr("ui_invalid_input_prefix") + " " + (messageResourceKey(detail)?.let { tr(it) } ?: detail)
    }
    return messageResourceKey(message)?.let { tr(it) } ?: message
}

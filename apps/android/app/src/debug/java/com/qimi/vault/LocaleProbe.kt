package com.qimi.vault

import android.content.Context

/** Public test data only. Does not open a vault or alter any cryptographic state. */
internal fun runLocaleChecks(context: Context): String {
    val previous = I18n.selected
    try {
        for ((code, expected) in listOf("en" to "Settings", "zh-CN" to "设置", "ja" to "設定")) {
            check(I18n.setLanguage(code))
            check(tr("ui_033_settings") == expected)
            check(tr("ui_015_verified_count_passwords", "count" to 7).contains("7"))
        }
        I18n.init(context)
        check(I18n.selected == "ja")
        check(tr("ui_033_settings") == "設定")
        val value = "Settings 設定 {name} 密码"
        check(tr("ui_027_delete_name", "name" to value).contains(value))
        return "PASS: EN/ZH/JA Android resources, language preference persistence, placeholder substitution, record text isolation\n"
    } finally { I18n.setLanguage(previous) }
}

package cn.enilu.hexa

import android.app.Application
import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.PersistableBundle
import android.provider.DocumentsContract
import android.view.WindowManager
import android.view.View
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.lifecycleScope
import java.util.concurrent.Executors
import kotlinx.coroutines.*
import uniffi.vault_ffi.Record
import uniffi.vault_ffi.Summary
import uniffi.vault_ffi.VaultSession
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

private val Sage = Color(0xFF27644E)
private val Paper = Color(0xFFF7F8F4)
private val Ink = Color(0xFF26382D)
private val Muted = Color(0xFF819079)

enum class Screen { LOCK, LIST, DETAIL, EDIT, SETTINGS, CHANGE, RESTORE, GESTURE }

enum class SortOrder {
    ADDED, UPDATED, NAME;
    fun next(): SortOrder = when (this) {
        ADDED -> UPDATED
        UPDATED -> NAME
        NAME -> ADDED
    }
    fun label(): String = when (this) {
        ADDED -> tr("ui_040_order_added")
        UPDATED -> tr("ui_sort_updated")
        NAME -> tr("ui_sort_name")
    }
}

internal fun splitTagTokens(raw: String): List<String> =
    raw.split(',', '，').map { it.trim() }.filter { it.isNotEmpty() }

internal fun mergeTags(existing: List<String>, additions: List<String>): List<String> {
    val result = mutableListOf<String>()
    val seen = mutableSetOf<String>()
    for (raw in existing + additions) {
        val tag = raw.trim()
        if (tag.isEmpty()) continue
        if (seen.add(tag.lowercase()) && result.size < 8) {
            result.add(tag)
        }
    }
    return result
}

class VaultModel(app: Application) : AndroidViewModel(app) {
    private val nativeDispatcher = Executors.newSingleThreadExecutor().asCoroutineDispatcher()
    private val vault = VaultSession(app.filesDir.resolve("personal.pvault").absolutePath)
    private val gestureStore = GestureStore(app)
    var gestureEnabled by mutableStateOf(false)
    var screen by mutableStateOf(Screen.LOCK)
    var exists by mutableStateOf(vault.exists())
    var busy by mutableStateOf(false)
    var message by mutableStateOf("")
    var summaries by mutableStateOf<List<Summary>>(emptyList())
    var current by mutableStateOf<Record?>(null)
    var query by mutableStateOf("")
    var favorites by mutableStateOf(false)
    var selectedTag by mutableStateOf<String?>(null)
    var sortOrder by mutableStateOf(SortOrder.ADDED)
    var epoch by mutableIntStateOf(0)
    var autoLock by mutableIntStateOf(300)
    var importCount by mutableStateOf<Long?>(null)
    private var importBytes: ByteArray? = null
    private var importPassword: String? = null
    private var timer: Job? = null
    private var isOpen = false

    init { viewModelScope.launch(nativeDispatcher) {
        val enabled = gestureStore.enabled()
        withContext(Dispatchers.Main) { gestureEnabled = enabled }
    } }

    fun setupGesture(master: String, pattern: String) = task {
        var installed = false
        try {
            native {
                val token = vault.createGestureToken(master, pattern)
                try { gestureStore.enable(token); installed = true } finally { token.fill(0) }
            }
            gestureEnabled = true; screen = Screen.SETTINGS; message = tr("ui_116_pattern_unlock_enabled_for_this_device_onl")
        } catch (e: Exception) {
            if (installed) { withContext(nativeDispatcher) { gestureStore.disable() }; gestureEnabled = false }
            throw e
        }
    }
    fun disableGesture() = task {
        native { gestureStore.disable() }; gestureEnabled = false; message = tr("ui_117_pattern_unlock_disabled")
    }
    fun unlockGesture(pattern: String) = task {
        val token = try { native { gestureStore.beginAttempt() } } catch (e: Exception) {
            if (e is CancellationException) throw e
            withContext(nativeDispatcher) { gestureStore.disable() }; gestureEnabled = false
            error(tr("ui_118_pattern_setup_is_invalid_unlock_with_your"))
        }
        try {
            native { vault.unlockGesture(token, pattern); gestureStore.succeeded() }
            isOpen = true; refresh(); screen = Screen.LIST
        } catch (e: Exception) {
            if (e is CancellationException) throw e
            withContext(nativeDispatcher) { vault.lock() }; isOpen = false
            val remaining = withContext(nativeDispatcher) { runCatching { gestureStore.remaining() }.getOrDefault(0) }
            if (remaining == 0) {
                withContext(nativeDispatcher) { gestureStore.disable(); vault.lock() }; gestureEnabled = false
                error(tr("ui_119_pattern_unlock_disabled_use_your_master_pa"))
            }
            error(tr("ui_120_incorrect_pattern_or_invalid_quick_unlock", "remaining" to remaining))
        } finally { token.fill(0) }
    }

    fun touch() {
        timer?.cancel()
        if (isOpen) timer = viewModelScope.launch { delay(autoLock * 1000L); lock() }
    }
    fun lock() {
        epoch++
        message = ""
        isOpen = false
        timer?.cancel()
        screen = Screen.LOCK
        summaries = emptyList(); current = null; query = ""; favorites = false; selectedTag = null; importPassword = null; importBytes = null; importCount = null
        // The native mutex serializes this with any in-progress save/derive.
        val generation = epoch
        viewModelScope.launch {
            val enabled = withContext(nativeDispatcher) { runCatching { vault.lock(); gestureStore.enabled() }.getOrDefault(false) }
            if (epoch == generation) gestureEnabled = enabled
        }
    }
    fun task(work: suspend () -> Unit) {
        if (busy) return
        busy = true; message = ""
        val generation = epoch
        viewModelScope.launch {
            try { work() } catch (e: Exception) {
                if (epoch == generation) message = uiError(e)
            } finally {
                if (epoch != generation) {
                    withContext(nativeDispatcher) { vault.lock() }
                    isOpen = false; screen = Screen.LOCK; summaries = emptyList(); current = null
                } else touch()
                busy = false
            }
        }
    }
    private suspend fun <T> native(work: () -> T): T {
        val generation = epoch
        val result = withContext(nativeDispatcher) { work() }
        if (generation != epoch) throw CancellationException(tr("ui_122_vault_is_locked"))
        return result
    }
    private suspend fun refresh() {
        summaries = native { vault.summaries() }
        exists = true
        val active = selectedTag?.lowercase()
        if (active != null && summaries.none { s -> s.tags.any { it.lowercase() == active } }) {
            selectedTag = null
        }
    }
    fun allTags(): List<Pair<String, Int>> {
        val counts = LinkedHashMap<String, Pair<String, Int>>()
        for (item in summaries) {
            for (tag in item.tags) {
                val key = tag.lowercase()
                val prev = counts[key]
                counts[key] = if (prev == null) tag to 1 else prev.first to (prev.second + 1)
            }
        }
        return counts.values.sortedWith(compareByDescending<Pair<String, Int>> { it.second }.thenBy { it.first.lowercase() })
    }
    fun unlock(password: String, create: Boolean) = task {
        gestureEnabled = native {
            if (create) vault.create(password) else vault.unlock(password)
            // Successful master proof resets remaining attempts, but never revives an exhausted token.
            runCatching {
                if (create) { gestureStore.disable(); false }
                else if (gestureStore.enabled()) { gestureStore.succeeded(); true } else false
            }.getOrElse { runCatching { gestureStore.disable() }; false }
        }
        isOpen = true; refresh(); screen = Screen.LIST
    }
    fun open(id: String) = task { current = native { vault.get(id) }; screen = Screen.DETAIL }
    fun save(record: Record) = task {
        native { vault.save(record) }
        current = null; query = ""; favorites = false; refresh(); screen = Screen.LIST; message = tr("ui_123_saved_on_this_device")
    }
    fun delete() { val id = current?.id ?: return; task { native { vault.delete(id) }; current = null; refresh(); screen = Screen.LIST } }
    fun toggleFavorite() { val r = current ?: return; task { native { vault.save(r.copy(favorite = !r.favorite)) }; current = native { vault.get(r.id) }; refresh() } }
    fun change(old: String, next: String) = task {
        native { vault.changeMaster(old, next) }
        // A rekey changes the vault salt as well, so even a stale token cannot unlock it.
        lock()
        try { withContext(nativeDispatcher) { gestureStore.disable() } } finally { gestureEnabled = false }
        message = tr("ui_124_master_password_changed_and_pattern_unlock")
    }
    suspend fun encryptedExport(): ByteArray = native { vault.exportBytes() }
    fun loadImport(bytes: ByteArray) { importBytes = bytes; importPassword = null; importCount = null; screen = Screen.RESTORE }
    fun verifyImport(password: String) = task {
        val bytes = importBytes ?: error(tr("ui_125_select_the_local_file_again"))
        importCount = native { vault.verifyImport(bytes, password).toLong() }
        importPassword = password
    }
    fun confirmImport() = task {
        val bytes = importBytes ?: error(tr("ui_126_select_the_file_again"))
        val password = importPassword ?: error(tr("ui_127_verify_the_backup_master_password_again"))
        // Revoke BEFORE replacement so restoring an older vault cannot resurrect a token.
        native { gestureStore.disable() }; gestureEnabled = false
        native { vault.restore(bytes, password) }
        importBytes = null; importPassword = null; importCount = null
        isOpen = true; refresh(); screen = Screen.LIST; message = tr("ui_128_local_vault_restored")
    }
    fun cancelImport() { importBytes = null; importPassword = null; importCount = null; screen = if (isOpen) Screen.SETTINGS else Screen.LOCK }
    fun beginEdit() { current = null; screen = Screen.EDIT }
    override fun onCleared() { vault.close(); nativeDispatcher.close(); super.onCleared() }
}

class MainActivity : ComponentActivity() {
    private val vm: VaultModel by viewModels()
    private var pendingExport: ByteArray? = null
    private val picker = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
        val uri = result.data?.data
        if (result.resultCode != RESULT_OK || uri == null) { pendingExport = null; return@registerForActivityResult }
        if (!isLocal(uri)) { vm.message = tr("ui_129_local_storage_only_cloud_and_network_provi"); pendingExport = null; return@registerForActivityResult }
        val data = pendingExport; pendingExport = null
        vm.task {
            withContext(Dispatchers.IO) {
                if (data != null) {
                    contentResolver.openOutputStream(uri, "wt")?.use { out -> out.write(data); out.flush() } ?: error(tr("ui_130_cannot_write_to_the_selected_local_file"))
                } else {
                    val bytes = contentResolver.openInputStream(uri)?.use { input ->
                        val out = java.io.ByteArrayOutputStream()
                        val buffer = ByteArray(8192)
                        while (true) { val n = input.read(buffer); if (n < 0) break; require(out.size() + n <= 16 * 1024 * 1024) { tr("ui_131_file_exceeds_the_16_mib_limit") }; out.write(buffer, 0, n) }
                        out.toByteArray() } ?: error(tr("ui_132_cannot_read_the_file"))
                    require(bytes.size <= 16 * 1024 * 1024) { tr("ui_131_file_exceeds_the_16_mib_limit") }
                    withContext(Dispatchers.Main) { vm.loadImport(bytes) }
                }
            }
            if (data != null) vm.message = tr("ui_133_encrypted_backup_exported_locally_vault_lo")
        }
    }
    private fun isLocal(uri: Uri): Boolean = uri.scheme == "content" && uri.authority in setOf("com.android.externalstorage.documents", "com.android.providers.downloads.documents")
    private fun pick(action: String) {
        picker.launch(Intent(action).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "application/octet-stream"
            putExtra(Intent.EXTRA_LOCAL_ONLY, true)
            if (action == Intent.ACTION_CREATE_DOCUMENT) putExtra(Intent.EXTRA_TITLE, "hexa-${System.currentTimeMillis()}.pvault")
        })
    }
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(null) // Never restore secrets from an Activity saved-state bundle.
        window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        window.decorView.importantForAutofill = View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS
        if (android.os.Build.VERSION.SDK_INT >= 30) window.decorView.importantForContentCapture = View.IMPORTANT_FOR_CONTENT_CAPTURE_NO_EXCLUDE_DESCENDANTS
        setContent {
            MaterialTheme(colorScheme = lightColorScheme(primary = Sage, background = Paper, surface = Color.White, onBackground = Ink, onSurface = Ink)) {
                Hexa(vm, onExport = {
                    vm.task { pendingExport = vm.encryptedExport(); pick(Intent.ACTION_CREATE_DOCUMENT) }
                }, onImport = { pick(Intent.ACTION_OPEN_DOCUMENT) }, onCopy = { text -> copySensitive(text) })
            }
        }
    }
    override fun onStop() { vm.lock(); super.onStop() }
    override fun onUserInteraction() { super.onUserInteraction(); vm.touch() }
    private fun copySensitive(text: String) {
        val clipboard = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        val label = "Hexa-${java.util.UUID.randomUUID()}"
        val clip = ClipData.newPlainText(label, text)
        clip.description.extras = PersistableBundle().apply { putBoolean("android.content.extra.IS_SENSITIVE", true) }
        clipboard.setPrimaryClip(clip)
        vm.message = tr("ui_134_copied_clearing_will_be_attempted_after_30")
        lifecycleScope.launch {
            delay(30_000)
            runCatching { if (clipboard.primaryClip?.description?.label == label && clipboard.primaryClip?.getItemAt(0)?.text?.toString() == text) clipboard.clearPrimaryClip() }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable private fun Hexa(vm: VaultModel, onExport: () -> Unit, onImport: () -> Unit, onCopy: (String) -> Unit) {
    var deleteConfirm by remember(vm.epoch) { mutableStateOf(false) }
    var discardConfirm by remember(vm.epoch) { mutableStateOf(false) }
    val snackbar = remember { SnackbarHostState() }
    LaunchedEffect(vm.message, vm.screen) { if (vm.screen != Screen.LOCK && vm.message.isNotEmpty()) { snackbar.showSnackbar(vm.message); vm.message = "" } }
    androidx.activity.compose.BackHandler(!vm.busy && vm.screen != Screen.LOCK && vm.screen != Screen.LIST) {
        if (vm.screen == Screen.EDIT) discardConfirm = true else if (vm.screen == Screen.RESTORE) vm.cancelImport() else { vm.current = null; vm.screen = if (vm.screen == Screen.GESTURE) Screen.SETTINGS else Screen.LIST }
    }
    androidx.activity.compose.BackHandler(vm.busy) { /* A committed file operation cannot be cancelled by navigation. */ }
    Scaffold(containerColor = Paper, snackbarHost = { SnackbarHost(snackbar) },
        topBar = {
            if (vm.screen != Screen.LOCK) TopAppBar(title = { Text(if (vm.screen == Screen.SETTINGS) tr("ui_033_settings") else "Hexa", fontWeight = FontWeight.SemiBold) },
                navigationIcon = { if (vm.screen !in listOf(Screen.LIST, Screen.SETTINGS)) IconButton(enabled = !vm.busy, onClick = { if(vm.screen == Screen.EDIT) discardConfirm = true else if(vm.screen == Screen.RESTORE) vm.cancelImport() else vm.screen = if (vm.screen == Screen.GESTURE) Screen.SETTINGS else Screen.LIST }) { Icon(Icons.Outlined.ArrowBack, tr("ui_135_back")) } },
                actions = { IconButton(onClick = { vm.lock() }) { Icon(Icons.Outlined.Lock, tr("ui_034_lock_vault")) } },
                colors = TopAppBarDefaults.topAppBarColors(containerColor = Paper))
        },
        bottomBar = {
            if (vm.screen in listOf(Screen.LIST, Screen.DETAIL, Screen.SETTINGS)) NavigationBar(containerColor = Color.White) {
                NavigationBarItem(selected = vm.screen != Screen.SETTINGS && !vm.favorites, onClick = { vm.favorites = false; vm.selectedTag = null; vm.current = null; vm.screen = Screen.LIST }, icon = { Icon(Icons.Outlined.GridView, null) }, label = { Text(tr("ui_136_vault")) })
                NavigationBarItem(selected = vm.screen != Screen.SETTINGS && vm.favorites, onClick = { vm.favorites = true; vm.selectedTag = null; vm.current = null; vm.screen = Screen.LIST }, icon = { Icon(Icons.Outlined.StarOutline, null) }, label = { Text(tr("ui_045_favorite")) })
                NavigationBarItem(selected = vm.screen == Screen.SETTINGS, onClick = { vm.current = null; vm.screen = Screen.SETTINGS }, icon = { Icon(Icons.Outlined.Settings, null) }, label = { Text(tr("ui_033_settings")) })
            }
        }) { padding ->
        Box(Modifier.fillMaxSize().padding(padding)) {
            when (vm.screen) {
                Screen.LOCK -> UnlockScreen(vm, onImport)
                Screen.LIST -> Column(Modifier.fillMaxSize().padding(horizontal = 22.dp)) {
                    val headingText = when {
                        vm.selectedTag != null -> "#${vm.selectedTag}"
                        vm.favorites -> tr("ui_032_favorites")
                        else -> tr("ui_031_all_passwords")
                    }
                    Row(Modifier.fillMaxWidth().padding(top = 20.dp, bottom = 16.dp), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                        Text(headingText, fontSize = 29.sp, fontWeight = FontWeight.SemiBold)
                        FilledIconButton(onClick = { vm.beginEdit() }) { Icon(Icons.Outlined.Add, tr("ui_063_add_password")) }
                    }
                    OutlinedTextField(value = vm.query, onValueChange = { vm.query = it; vm.touch() }, placeholder = { Text(tr("ui_137_search_name_or_username")) }, leadingIcon = { Icon(Icons.Outlined.Search, null) }, singleLine = true, modifier = Modifier.fillMaxWidth(), shape = RoundedCornerShape(12.dp))
                    val allTags = vm.allTags()
                    if (allTags.isNotEmpty()) {
                        LazyRow(modifier = Modifier.fillMaxWidth().padding(top = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            item {
                                FilterChip(
                                    selected = vm.selectedTag == null,
                                    onClick = { vm.selectedTag = null; vm.touch() },
                                    label = { Text(tr("ui_all_tags"), fontSize = 12.sp) }
                                )
                            }
                            items(allTags, key = { it.first.lowercase() }) { (tag, count) ->
                                FilterChip(
                                    selected = vm.selectedTag?.equals(tag, ignoreCase = true) == true,
                                    onClick = {
                                        vm.selectedTag = if (vm.selectedTag?.equals(tag, ignoreCase = true) == true) null else tag
                                        vm.favorites = false
                                        vm.touch()
                                    },
                                    label = { Text("#$tag ($count)", fontSize = 12.sp) }
                                )
                            }
                        }
                    }
                    val activeTag = vm.selectedTag?.lowercase()
                    val filtered = vm.summaries.filter { item ->
                        val matchesScope = when {
                            activeTag != null -> item.tags.any { it.lowercase() == activeTag }
                            vm.favorites -> item.favorite
                            else -> true
                        }
                        if (!matchesScope) return@filter false
                        if (vm.query.isEmpty()) return@filter true
                        item.title.contains(vm.query, ignoreCase = true) ||
                            item.username.contains(vm.query, ignoreCase = true) ||
                            item.url.contains(vm.query, ignoreCase = true) ||
                            item.notes.contains(vm.query, ignoreCase = true) ||
                            item.tags.any { it.contains(vm.query, ignoreCase = true) }
                    }
                    val rows = when (vm.sortOrder) {
                        SortOrder.ADDED -> filtered
                        SortOrder.UPDATED -> filtered.sortedByDescending { it.updatedAt }
                        SortOrder.NAME -> filtered.sortedWith(compareBy<Summary> { it.title.lowercase() }.thenBy { it.title })
                    }
                    Row(Modifier.fillMaxWidth().padding(vertical = 12.dp), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                        Text(tr("ui_138_count_passwords_fully_offline", "count" to rows.size), color = Muted, fontSize = 11.sp)
                        TextButton(onClick = { vm.sortOrder = vm.sortOrder.next(); vm.touch() }, contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp)) {
                            Text(vm.sortOrder.label(), fontSize = 11.sp, color = Muted)
                        }
                    }
                    LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        items(rows, key = { it.id }) { item ->
                            Card(onClick = { vm.open(item.id) }, colors = CardDefaults.cardColors(containerColor = Color.White), modifier = Modifier.fillMaxWidth()) {
                                Row(Modifier.fillMaxWidth().padding(17.dp), verticalAlignment = Alignment.CenterVertically) {
                                    Box(Modifier.size(42.dp).background(Color(0xFFEAF1E4), RoundedCornerShape(12.dp)), contentAlignment = Alignment.Center) { Text(item.title.take(1), color = Sage, fontSize = 20.sp) }
                                    Column(Modifier.weight(1f).padding(start = 14.dp)) {
                                        Text(item.title, fontWeight = FontWeight.Medium)
                                        Text(item.username.ifEmpty { tr("ui_036_no_username") }, fontSize = 11.sp, color = Muted)
                                        if (item.tags.isNotEmpty()) {
                                            Row(Modifier.padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                                item.tags.take(3).forEach { tag ->
                                                    Box(Modifier.background(Color(0xFFE8F0E2), RoundedCornerShape(999.dp)).padding(horizontal = 8.dp, vertical = 2.dp)) {
                                                        Text("#$tag", fontSize = 10.sp, color = Sage)
                                                    }
                                                }
                                                if (item.tags.size > 3) {
                                                    Text("+${item.tags.size - 3}", fontSize = 10.sp, color = Muted)
                                                }
                                            }
                                        }
                                    }
                                    Icon(Icons.Outlined.ChevronRight, null, tint = Muted)
                                }
                            }
                        }
                        if (rows.isEmpty()) item { Text(if (vm.query.isNotEmpty() || vm.selectedTag != null) tr("ui_139_no_matching_passwords") else tr("ui_140_no_records_yet_use_to_add_one"), color = Muted, modifier = Modifier.padding(20.dp)) }
                    }
                }
                Screen.DETAIL -> vm.current?.let { r -> DetailScreen(r, onCopy, { vm.toggleFavorite() }, { vm.screen = Screen.EDIT }, { deleteConfirm = true }, onTagClick = { tag -> vm.selectedTag = tag; vm.favorites = false; vm.current = null; vm.screen = Screen.LIST }) }
                Screen.EDIT -> EditScreen(vm.current, existingTags = vm.allTags().map { it.first }, initialTag = vm.selectedTag, onSave = { vm.save(it) }, onCancel = { discardConfirm = true }, onInteract = { vm.touch() })
                Screen.SETTINGS -> SettingsScreen(vm, onExport, onImport)
                Screen.CHANGE -> ChangeScreen(vm)
                Screen.RESTORE -> RestoreScreen(vm)
                Screen.GESTURE -> GestureSetupScreen(vm)
            }
            if (vm.busy) Box(Modifier.fillMaxSize().background(Paper.copy(alpha = .9f)).clickable(enabled = true, onClick = {}), contentAlignment = Alignment.Center) { Column(horizontalAlignment = Alignment.CenterHorizontally) { CircularProgressIndicator(); Text(tr("ui_010_processing_the_local_encrypted_file"), modifier = Modifier.padding(top = 18.dp), color = Muted) } }
        }
    }
    if (discardConfirm) AlertDialog(onDismissRequest = { discardConfirm = false }, title = { Text(tr("ui_022_discard_unsaved_changes")) }, text = { Text(tr("ui_141_leaving_will_clear_your_unsaved_edits")) }, confirmButton = { TextButton(onClick = { discardConfirm = false; vm.current = null; vm.screen = Screen.LIST }) { Text(tr("ui_025_discard_changes")) } }, dismissButton = { TextButton(onClick = { discardConfirm = false }) { Text(tr("ui_024_keep_editing")) } })
    if (deleteConfirm) AlertDialog(onDismissRequest = { deleteConfirm = false }, title = { Text(tr("ui_142_delete_this_password")) }, text = { Text(tr("ui_028_this_deletes_the_local_record_older_encryp")) }, confirmButton = { TextButton(onClick = { deleteConfirm = false; vm.delete() }) { Text(tr("ui_029_delete")) } }, dismissButton = { TextButton(onClick = { deleteConfirm = false }) { Text(tr("ui_017_cancel")) } })
}

@Composable internal fun UnlockScreen(vm: VaultModel, onImport: () -> Unit) {
    var password by remember(vm.epoch, vm.exists) { mutableStateOf("") }
    var confirm by remember(vm.epoch, vm.exists) { mutableStateOf("") }
    var error by remember(vm.epoch) { mutableStateOf("") }
    var useGesture by remember(vm.epoch, vm.gestureEnabled) { mutableStateOf(vm.exists && vm.gestureEnabled) }
    var more by remember { mutableStateOf(false) }
    var about by remember { mutableStateOf(false) }
    val submit = {
        if (!vm.busy) {
            if (!vm.exists && password != confirm) error = tr("ui_020_the_master_passwords_do_not_match")
            else { error = ""; vm.unlock(password, !vm.exists); password = ""; confirm = "" }
        }
    }
    val message = (error.ifEmpty { vm.message }).let { messageResourceKey(it)?.let { key -> tr(key) } ?: it }
    BoxWithConstraints(Modifier.fillMaxSize().imePadding()) {
        val availableHeight = maxHeight
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState())) {
            Row(Modifier.fillMaxWidth().height(64.dp).padding(horizontal = 12.dp), horizontalArrangement = Arrangement.End, verticalAlignment = Alignment.CenterVertically) {
                LanguagePicker(compact = true, enabled = !vm.busy) { vm.message = it }
                Box {
                    IconButton(onClick = { more = true }, enabled = !vm.busy) { Icon(Icons.Outlined.MoreHoriz, tr("ui_more"), tint = Muted) }
                    DropdownMenu(expanded = more && !vm.busy, onDismissRequest = { more = false }) {
                        DropdownMenuItem(text = { Text(tr("ui_restore_backup")) }, onClick = { more = false; onImport() })
                        DropdownMenuItem(text = { Text(tr("ui_about_hexa")) }, onClick = { more = false; about = true })
                    }
                }
            }
            Box(Modifier.fillMaxWidth().heightIn(min = (availableHeight - 64.dp).coerceAtLeast(0.dp)).padding(start = 30.dp, end = 30.dp, top = 24.dp, bottom = 80.dp), contentAlignment = Alignment.Center) {
                Column(Modifier.widthIn(max = 320.dp).fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
                    Box(Modifier.size(46.dp).background(Sage, RoundedCornerShape(12.dp)), contentAlignment = Alignment.Center) {
                        Icon(Icons.Outlined.VerifiedUser, null, tint = Color.White, modifier = Modifier.size(30.dp))
                    }
                    Text("Hexa", fontSize = 29.sp, fontWeight = FontWeight.SemiBold, color = Ink, modifier = Modifier.padding(top = 16.dp))
                    Text(tr("ui_slogan"), fontSize = 11.sp, lineHeight = 18.sp, color = Muted, modifier = Modifier.padding(top = 8.dp, bottom = 27.dp))
                    if (useGesture && vm.gestureEnabled) {
                        Text(tr("ui_145_draw_your_unlock_pattern"), color = Sage, fontSize = 13.sp)
                        PatternPad(enabled = !vm.busy, reset = vm.epoch, modifier = Modifier.widthIn(max = 280.dp).fillMaxWidth()) { pattern ->
                            if (pattern.length < 6) error = tr("ui_146_connect_at_least_6_different_dots")
                            else { error = ""; vm.unlockGesture(pattern) }
                        }
                        if (message.isNotEmpty()) Text(message, color = MaterialTheme.colorScheme.error, fontSize = 12.sp, modifier = Modifier.fillMaxWidth().padding(top = 8.dp))
                        TextButton(onClick = { useGesture = false; error = ""; vm.message = "" }, enabled = !vm.busy) { Text(tr("ui_147_use_master_password"), fontSize = 12.sp) }
                    } else {
                        SecretInput(password, { password = it; error = ""; vm.message = ""; vm.touch() }, if(vm.exists) tr("ui_080_master_password") else tr("ui_unlock_password_hint_create"), compact = true, enabled = !vm.busy, onSubmit = if (vm.exists) submit else null)
                        if (!vm.exists) {
                            Spacer(Modifier.height(12.dp))
                            SecretInput(confirm, { confirm = it; error = ""; vm.message = "" }, tr("ui_102_confirm_master_password"), compact = true, enabled = !vm.busy, onSubmit = submit)
                        }
                        if (message.isNotEmpty()) Text(message, color = MaterialTheme.colorScheme.error, fontSize = 12.sp, modifier = Modifier.fillMaxWidth().padding(top = 8.dp))
                        Button(onClick = submit, modifier = Modifier.fillMaxWidth().padding(top = 12.dp).heightIn(min = 48.dp), enabled = !vm.busy, shape = RoundedCornerShape(8.dp)) {
                            if (vm.busy) CircularProgressIndicator(Modifier.size(18.dp), strokeWidth = 2.dp, color = MaterialTheme.colorScheme.primary)
                            else Text(if(vm.exists) tr("ui_unlock") else tr("ui_103_create_vault"))
                        }
                        if (!vm.exists) Text(tr("ui_master_unrecoverable"), color = Muted, fontSize = 11.sp, lineHeight = 18.sp, modifier = Modifier.padding(top = 16.dp))
                        if (vm.exists && vm.gestureEnabled) TextButton(onClick = { password = ""; useGesture = true; error = ""; vm.message = "" }, enabled = !vm.busy, modifier = Modifier.padding(top = 8.dp)) { Text(tr("ui_149_use_pattern_unlock"), fontSize = 12.sp) }
                    }
                }
            }
        }
    }
    if (about) AlertDialog(onDismissRequest = { about = false }, title = { Text("Hexa") }, text = { Text(tr("ui_slogan") + "\n\n" + tr("ui_092_fully_offline_your_passwords_stay_with_you") + "\n" + BuildConfig.VERSION_NAME) }, confirmButton = { TextButton(onClick = { about = false }) { Text(tr("ui_017_cancel")) } })
}
@Composable private fun SecretInput(value: String, onChange: (String) -> Unit, label: String, compact: Boolean = false, enabled: Boolean = true, onSubmit: (() -> Unit)? = null) {
    var reveal by remember { mutableStateOf(false) }
    OutlinedTextField(value = value, onValueChange = onChange, label = if (compact) null else { { Text(label) } }, placeholder = if (compact) { { Text(label, fontSize = 12.sp) } } else null, singleLine = true, enabled = enabled, shape = if (compact) RoundedCornerShape(8.dp) else OutlinedTextFieldDefaults.shape,
        visualTransformation = if(reveal) VisualTransformation.None else PasswordVisualTransformation(),
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, autoCorrectEnabled = false, imeAction = if (onSubmit != null) ImeAction.Done else if (compact) ImeAction.Next else ImeAction.Default),
        keyboardActions = KeyboardActions(onDone = { onSubmit?.invoke() }),
        trailingIcon = { IconButton(enabled = enabled, onClick = { reveal = !reveal }) { Icon(if(reveal) Icons.Outlined.VisibilityOff else Icons.Outlined.Visibility, tr("ui_151_show_or_hide_password")) } }, modifier = Modifier.fillMaxWidth().semantics { contentDescription = label })
}
@Composable private fun DetailScreen(r: Record, copy: (String) -> Unit, favorite: () -> Unit, edit: () -> Unit, delete: () -> Unit, onTagClick: (String) -> Unit) {
    var reveal by remember(r.id) { mutableStateOf(false) }
    LaunchedEffect(reveal) { if(reveal) { delay(15_000); reveal = false } }
    LazyColumn(Modifier.fillMaxSize().padding(horizontal = 23.dp), verticalArrangement = Arrangement.spacedBy(18.dp)) {
        item {
            Column(Modifier.fillMaxWidth().padding(vertical = 15.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                Box(Modifier.size(66.dp).background(Color(0xFFEAF1E4), RoundedCornerShape(21.dp)), contentAlignment = Alignment.Center) { Text(r.title.take(1), fontSize = 30.sp, color = Sage) }
                Text(r.title, fontSize = 28.sp, modifier = Modifier.padding(top = 16.dp), fontWeight = FontWeight.SemiBold)
                if (r.tags.isNotEmpty()) {
                    LazyRow(modifier = Modifier.padding(top = 10.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        items(r.tags) { tag ->
                            Box(Modifier.background(Color(0xFFE8F0E2), RoundedCornerShape(999.dp)).clickable { onTagClick(tag) }.padding(horizontal = 12.dp, vertical = 4.dp)) {
                                Text("#$tag", fontSize = 12.sp, color = Sage)
                            }
                        }
                    }
                }
                Row { TextButton(onClick = favorite) { Text(if(r.favorite) tr("ui_152_favorited") else tr("ui_153_favorite")) }; TextButton(onClick = edit) { Text(tr("ui_154_edit")) } }
            }
        }
        item { ValueCard(tr("ui_049_username"), r.username.ifEmpty { tr("ui_052_not_set") }, { copy(r.username) }) }
        item { ValueCard(tr("ui_050_password"), if(reveal) r.password else "••••••••••••", { copy(r.password) }, { reveal = !reveal }) }
        if (r.url.isNotEmpty()) item { ValueCard(tr("ui_155_url_text_only_no_network"), r.url, { copy(r.url) }) }
        item { Card(colors = CardDefaults.cardColors(containerColor = Color(0xFFEEF3E7))) { Column(Modifier.fillMaxWidth().padding(18.dp)) { Text(tr("ui_053_notes"), color = Muted, fontSize = 11.sp); Text(r.notes.ifEmpty { tr("ui_054_no_notes") }, fontSize = 13.sp, modifier = Modifier.padding(top = 10.dp)) } } }
        item { Text(tr("ui_156_updated_date", "date" to SimpleDateFormat("yyyy-MM-dd HH:mm", I18n.locale()).format(Date(r.updatedAt))), color = Muted, fontSize = 11.sp) }
        item { TextButton(onClick = delete) { Text(tr("ui_057_delete_this_password"), color = Color(0xFFA65B4F)) }; Spacer(Modifier.height(20.dp)) }
    }
}
@Composable private fun ValueCard(label: String, value: String, copy: () -> Unit, reveal: (() -> Unit)? = null) {
    Card(colors = CardDefaults.cardColors(containerColor = Color.White)) {
        Row(Modifier.fillMaxWidth().padding(17.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) { Text(label, color = Muted, fontSize = 11.sp); Text(value, modifier = Modifier.padding(top = 9.dp), fontSize = 14.sp) }
            if(reveal != null) IconButton(onClick = reveal) { Icon(Icons.Outlined.Visibility, tr("ui_151_show_or_hide_password"), tint = Muted) }
            IconButton(onClick = copy) { Icon(Icons.Outlined.ContentCopy, tr("ui_062_copy"), tint = Muted) }
        }
    }
}
@Composable private fun EditScreen(r: Record?, existingTags: List<String>, initialTag: String?, onSave: (Record) -> Unit, onCancel: () -> Unit, onInteract: () -> Unit) {
    var title by remember { mutableStateOf(r?.title ?: "") }; var user by remember { mutableStateOf(r?.username ?: "") }
    var password by remember { mutableStateOf(r?.password ?: "") }; var url by remember { mutableStateOf(r?.url ?: "") }; var notes by remember { mutableStateOf(r?.notes ?: "") }
    var tags by remember { mutableStateOf(r?.tags ?: listOfNotNull(initialTag)) }
    var tagInput by remember { mutableStateOf("") }
    val commitTag = {
        val tokens = splitTagTokens(tagInput)
        if (tokens.isNotEmpty()) {
            tags = mergeTags(tags, tokens)
            tagInput = ""
            onInteract()
        }
    }
    val suggestions = existingTags.filter { cand -> tags.none { it.equals(cand, ignoreCase = true) } }.take(12)
    LazyColumn(Modifier.fillMaxSize().padding(horizontal = 23.dp), verticalArrangement = Arrangement.spacedBy(15.dp)) {
        item { Text(if(r == null) tr("ui_063_add_password") else tr("ui_046_edit_password"), fontSize = 26.sp, fontWeight = FontWeight.SemiBold) }
        item { OutlinedTextField(title, { title = it; onInteract() }, label = { Text(tr("ui_069_name")) }, modifier = Modifier.fillMaxWidth(), singleLine = true) }
        item { OutlinedTextField(user, { user = it; onInteract() }, label = { Text(tr("ui_049_username")) }, modifier = Modifier.fillMaxWidth(), singleLine = true) }
        item { SecretInput(password, { password = it; onInteract() }, tr("ui_070_password")) }
        item { OutlinedTextField(url, { url = it; onInteract() }, label = { Text(tr("ui_157_url_text_only")) }, modifier = Modifier.fillMaxWidth(), singleLine = true) }
        item {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(tr("ui_tags"), fontSize = 12.sp, color = Muted)
                if (tags.isNotEmpty()) {
                    LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        items(tags) { tag ->
                            InputChip(
                                selected = true,
                                onClick = { tags = tags.filterNot { it.equals(tag, ignoreCase = true) }; onInteract() },
                                label = { Text("#$tag ×", fontSize = 12.sp) }
                            )
                        }
                    }
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    OutlinedTextField(
                        value = tagInput,
                        onValueChange = {
                            if (it.contains(',') || it.contains('，')) {
                                tags = mergeTags(tags, splitTagTokens(it))
                                tagInput = ""
                            } else {
                                tagInput = it
                            }
                            onInteract()
                        },
                        placeholder = { Text(tr("ui_tags_hint"), fontSize = 12.sp) },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                        keyboardActions = KeyboardActions(onDone = { commitTag() }),
                        modifier = Modifier.weight(1f)
                    )
                    OutlinedButton(onClick = commitTag, enabled = tagInput.isNotBlank()) { Text(tr("ui_add_tag")) }
                }
                if (suggestions.isNotEmpty()) {
                    LazyRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        items(suggestions) { cand ->
                            AssistChip(
                                onClick = { tags = mergeTags(tags, listOf(cand)); onInteract() },
                                label = { Text("+ #$cand", fontSize = 11.sp) }
                            )
                        }
                    }
                }
            }
        }
        item { OutlinedTextField(notes, { notes = it; onInteract() }, label = { Text(tr("ui_053_notes")) }, modifier = Modifier.fillMaxWidth(), minLines = 3) }
        item { Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) { OutlinedButton(onClick = onCancel, modifier = Modifier.weight(1f)) { Text(tr("ui_017_cancel")) }; Button(onClick = { val finalTags = mergeTags(tags, splitTagTokens(tagInput)); onSave(Record(r?.id ?: "", title, user, password, url, notes, finalTags, r?.favorite ?: false, r?.createdAt ?: 0, r?.updatedAt ?: 0)) }, enabled = title.isNotBlank() && password.isNotEmpty(), modifier = Modifier.weight(1f)) { Text(tr("ui_075_save_password")) } }; Spacer(Modifier.height(30.dp)) }
    }
}
@Composable private fun SettingsScreen(vm: VaultModel, export: () -> Unit, restore: () -> Unit) {
    LazyColumn(Modifier.fillMaxSize().padding(horizontal = 23.dp), verticalArrangement = Arrangement.spacedBy(15.dp)) {
        item { LanguagePicker { vm.message = it } }
        item { Text(tr("ui_158_keep_your_private_collection_safe"), color = Muted, modifier = Modifier.padding(bottom = 10.dp)) }
        item { SettingButton(tr("ui_064_change_master_password"), tr("ui_159_unlock_again_after_changing_the_master_pas")) { vm.screen = Screen.CHANGE } }
        item { SettingButton(if (vm.gestureEnabled) tr("ui_160_reset_unlock_pattern") else tr("ui_161_enable_pattern_unlock"), if (vm.gestureEnabled) tr("ui_162_enabled_this_device_only_disabled_after_5") else tr("ui_163_open_quickly_with_a_3_3_pattern_your_maste")) { vm.screen = Screen.GESTURE } }
        if (vm.gestureEnabled) item { TextButton(onClick = { vm.disableGesture() }, enabled = !vm.busy) { Text(tr("ui_164_disable_pattern_unlock")) } }
        item { Card(colors = CardDefaults.cardColors(containerColor = Color.White)) { Row(Modifier.fillMaxWidth().padding(16.dp), verticalAlignment = Alignment.CenterVertically) { Text(tr("ui_083_auto_lock"), Modifier.weight(1f)); listOf(60 to tr("ui_165_1_min"),300 to tr("ui_166_5_min"),900 to tr("ui_167_15_min")).forEach { (v,t) -> TextButton(onClick = { vm.autoLock = v; vm.touch() }) { Text(if(vm.autoLock == v) "✓ $t" else t) } } } } }
        item { Text(tr("ui_088_local_backup_and_transfer"), color = Muted, fontSize = 12.sp, modifier = Modifier.padding(top = 10.dp)) }
        item { SettingButton(tr("ui_089_export_encrypted_vault"), tr("ui_168_save_locally_import_on_windows_or_android"), export) }
        item { SettingButton(tr("ui_065_restore_local_vault"), tr("ui_169_import_a_pvault_file_to_replace_the_local"), restore) }
        item { Card(colors = CardDefaults.cardColors(containerColor = Color(0xFFEBF2E3))) { Column(Modifier.fillMaxWidth().padding(18.dp)) { Text(tr("ui_092_fully_offline_your_passwords_stay_with_you"), color = Sage, fontWeight = FontWeight.Medium); Text(tr("ui_170_no_cloud_sync_telemetry_or_online_updates"), color = Muted, fontSize = 12.sp, lineHeight = 22.sp, modifier = Modifier.padding(top = 10.dp)) } } }
        item { Text(tr("ui_171_hexa_version_offline_password_vault", "version" to BuildConfig.VERSION_NAME), color = Muted, fontSize = 11.sp); Spacer(Modifier.height(20.dp)) }
    }
}
@Composable private fun GestureSetupScreen(vm: VaultModel) {
    var master by remember(vm.epoch) { mutableStateOf("") }
    var first by remember(vm.epoch) { mutableStateOf("") }
    var drawing by remember(vm.epoch) { mutableStateOf(false) }
    var error by remember(vm.epoch) { mutableStateOf("") }
    Column(Modifier.fillMaxSize().imePadding().verticalScroll(rememberScrollState()).padding(23.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(15.dp)) {
        Text(tr("ui_172_set_unlock_pattern"), fontSize = 26.sp, fontWeight = FontWeight.SemiBold)
        Text(tr("ui_173_patterns_are_easier_to_guess_and_are_only"), color = Muted, fontSize = 12.sp)
        if (!drawing) {
            SecretInput(master, { master = it; vm.touch() }, tr("ui_003_current_master_password"))
            Button(onClick = { drawing = true; error = "" }, enabled = master.isNotEmpty() && !vm.busy) { Text(tr("ui_174_continue_to_pattern_setup")) }
        } else {
            Text(if (first.isEmpty()) tr("ui_175_draw_a_pattern_connecting_at_least_6_diffe") else tr("ui_176_draw_the_same_pattern_again_to_verify_your"), fontSize = 14.sp, color = Sage)
            PatternPad(enabled = !vm.busy, reset = vm.epoch, modifier = Modifier.width(300.dp)) { pattern ->
                vm.touch()
                when {
                    pattern.length < 6 -> error = tr("ui_146_connect_at_least_6_different_dots")
                    first.isEmpty() -> { first = pattern; error = "" }
                    first != pattern -> { first = ""; error = tr("ui_177_patterns_do_not_match_draw_again") }
                    else -> { vm.setupGesture(master, pattern); master = ""; first = ""; drawing = false; error = "" }
                }
            }
            Text(error, color = MaterialTheme.colorScheme.error, fontSize = 12.sp)
            TextButton(onClick = { first = ""; drawing = false; error = "" }, enabled = !vm.busy) { Text(tr("ui_178_enter_master_password_again")) }
        }
        TextButton(onClick = { vm.screen = Screen.SETTINGS }, enabled = !vm.busy) { Text(tr("ui_017_cancel")) }
    }
}
@Composable private fun SettingButton(title: String, subtitle: String, click: () -> Unit) {
    Card(onClick = click, colors = CardDefaults.cardColors(containerColor = Color.White)) { Row(Modifier.fillMaxWidth().padding(18.dp), verticalAlignment = Alignment.CenterVertically) { Column(Modifier.weight(1f)) { Text(title, fontSize = 14.sp); Text(subtitle, color = Muted, fontSize = 11.sp, modifier = Modifier.padding(top = 6.dp)) }; Icon(Icons.Outlined.ChevronRight, null, tint = Muted) } }
}
@Composable private fun ChangeScreen(vm: VaultModel) {
    var old by remember { mutableStateOf("") }; var next by remember { mutableStateOf("") }; var confirm by remember { mutableStateOf("") }
    Column(Modifier.fillMaxSize().padding(23.dp), verticalArrangement = Arrangement.spacedBy(20.dp)) {
        Text(tr("ui_064_change_master_password"), fontSize = 26.sp); SecretInput(old, { old = it; vm.touch() }, tr("ui_003_current_master_password")); SecretInput(next, { next = it; vm.touch() }, tr("ui_072_new_master_password_at_least_12_characters")); SecretInput(confirm, { confirm = it; vm.touch() }, tr("ui_074_confirm_new_master_password"))
        Text(tr("ui_179_older_backups_still_need_the_master_passwo"), fontSize = 12.sp, color = Muted)
        Button(onClick = { if(next != confirm) vm.message = tr("ui_021_the_new_master_passwords_do_not_match") else vm.change(old,next) }, modifier = Modifier.fillMaxWidth(), enabled = !vm.busy) { Text(tr("ui_077_change_and_lock")) }
    }
}
@Composable private fun RestoreScreen(vm: VaultModel) {
    var password by remember { mutableStateOf("") }
    Column(Modifier.fillMaxSize().padding(23.dp), verticalArrangement = Arrangement.spacedBy(22.dp)) {
        Text(tr("ui_065_restore_local_vault"), fontSize = 26.sp)
        Text(tr("ui_180_enter_the_master_password_used_when_this_f"), color = Muted, fontSize = 13.sp)
        SecretInput(password, { password = it }, tr("ui_073_backup_master_password"))
        Button(onClick = { vm.verifyImport(password) }, modifier = Modifier.fillMaxWidth(), enabled = !vm.busy) { Text(tr("ui_181_verify_backup")) }
        TextButton(onClick = { vm.cancelImport() }) { Text(tr("ui_017_cancel")) }
    }
    if (vm.importCount != null) AlertDialog(onDismissRequest = { vm.importCount = null }, title = { Text(tr("ui_182_replace_the_local_vault")) }, text = { Text(tr("ui_183_verified_count_records_this_replaces_the_e", "count" to vm.importCount)) }, confirmButton = { TextButton(onClick = { vm.confirmImport() }) { Text(tr("ui_018_restore")) } }, dismissButton = { TextButton(onClick = { vm.importCount = null }) { Text(tr("ui_017_cancel")) } })
}

@Composable private fun LanguagePicker(compact: Boolean = false, enabled: Boolean = true, onError: (String) -> Unit) {
    var choosing by remember { mutableStateOf(false) }
    TextButton(onClick = { choosing = true }, enabled = enabled, modifier = Modifier.semantics { contentDescription = tr("ui_language") }) {
        Text(if (compact) (when (I18n.locale().language) { "zh" -> "中文"; "ja" -> "日本語"; else -> "EN" }) + " ▾" else tr("ui_language") + ": " + I18n.displayName(I18n.selected), fontSize = if (compact) 12.sp else 14.sp, color = if (compact) Muted else Sage)
    }
    if (choosing) AlertDialog(
        onDismissRequest = { choosing = false }, title = { Text(tr("ui_language")) },
        text = { Column { I18n.options.forEach { code ->
            TextButton(onClick = {
                if (!I18n.setLanguage(code)) onError(tr("ui_language_saved_error"))
                choosing = false
            }, modifier = Modifier.fillMaxWidth()) {
                Text((if (I18n.selected == code) "✓ " else "") + I18n.displayName(code))
            }
        } } },
        confirmButton = { TextButton(onClick = { choosing = false }) { Text(tr("ui_017_cancel")) } }
    )
}

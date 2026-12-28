use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
extern crate gpui_kit as gpui;
mod language;
mod platform;
use gpui_kit::{
    component::{
        button::*,
        input::{Input, InputEvent, InputState, Textarea, TextareaState},
        *,
    },
    *,
};
use language::{tr, tx};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use uuid::Uuid;
use vault_core::{Entry, Vault};
use zeroize::Zeroizing;
const INK: u32 = 0x24392f;
const MUTED: u32 = 0x83917f;
const GREEN: u32 = 0x27644e;
const LINE: u32 = 0xe5ebe1;
const PAPER: u32 = 0xf7f9f4;
const SOFT: u32 = 0xeaf1e5;
const DEFAULT_WINDOW_WIDTH: f32 = 1120.;
const DEFAULT_WINDOW_HEIGHT: f32 = 740.;
const MIN_WINDOW_WIDTH: f32 = 880.;
const MIN_WINDOW_HEIGHT: f32 = 580.;
const WINDOW_MARGIN_X: f32 = 48.;
const WINDOW_MARGIN_TOP: f32 = 44.;
const WINDOW_MARGIN_BOTTOM: f32 = 48.;
const WINDOW_PREF_FILE: &str = "ui-window";
actions!(hexa, [LockNow, NewEntry, SaveEntry, QuitApp, CancelForm]);
// Local embedded assets only.

assets::icon_assets!(
    ExtraAssets,
    [
        ShieldCheck,
        Lock,
        LayoutDashboard,
        SquarePen,
        Download,
        Upload,
        CircleAlert
    ]
);
struct AppAssets;
impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> anyhow::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        if let Some(asset) = ExtraAssets.load(path)? {
            Ok(Some(asset))
        } else {
            assets::Assets.load(path)
        }
    }
    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        let mut result = assets::Assets.list(path)?;
        result.extend(ExtraAssets.list(path)?);
        Ok(result)
    }
}

struct Offline;
impl http_client::HttpClient for Offline {
    fn user_agent(&self) -> Option<&http_client::http::HeaderValue> {
        None
    }
    fn proxy(&self) -> Option<&http_client::Url> {
        None
    }
    fn send(
        &self,
        _: http_client::Request<http_client::AsyncBody>,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<
                    Output = anyhow::Result<http_client::Response<http_client::AsyncBody>>,
                > + Send,
        >,
    > {
        Box::pin(async { anyhow::bail!(tr("ui_000_hexa_blocks_network_access")) })
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Locked,
    Main,
    Edit,
    Settings,
    Change,
    Import,
}
#[derive(Clone)]
enum Nav {
    All,
    Favorites,
    Tag(String),
    New,
    Settings,
    Cancel,
    Quit,
    Edit,
}
#[derive(Clone, Copy, PartialEq)]
enum SortOrder {
    Added,
    Updated,
    Name,
}
impl SortOrder {
    fn next(self) -> Self {
        match self {
            Self::Added => Self::Updated,
            Self::Updated => Self::Name,
            Self::Name => Self::Added,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Added => tr("ui_040_order_added"),
            Self::Updated => tr("ui_sort_updated"),
            Self::Name => tr("ui_sort_name"),
        }
    }
}
struct Row {
    id: Uuid,
    title: String,
    user: String,
    url: String,
    notes: String,
    tags: Vec<String>,
    favorite: bool,
    updated_at: i64,
}
struct Inputs {
    master: Entity<InputState>,
    confirm: Entity<InputState>,
    old: Entity<InputState>,
    title: Entity<InputState>,
    user: Entity<InputState>,
    password: Entity<InputState>,
    url: Entity<InputState>,
    tags: Entity<InputState>,
    search: Entity<InputState>,
    notes: Entity<TextareaState>,
}
impl Inputs {
    fn new(create: bool, w: &mut Window, cx: &mut Context<Ui>) -> Self {
        fn field(
            cx: &mut Context<Ui>,
            w: &mut Window,
            hint: &str,
            masked: bool,
        ) -> Entity<InputState> {
            cx.new(|cx| {
                InputState::new(w, cx)
                    .placeholder(hint)
                    .masked(masked)
                    .context_menu(false)
            })
        }
        Self {
            master: field(cx, w, tr(if create { "ui_unlock_password_hint_create" } else { "ui_080_master_password" }), true),
            confirm: field(cx, w, tr("ui_102_confirm_master_password"), true),
            old: field(cx, w, tr("ui_003_current_master_password"), true),
            title: field(cx, w, tr("ui_004_e_g_github_email_home_wi_fi"), false),
            user: field(cx, w, tr("ui_005_email_phone_number_or_username"), false),
            password: field(cx, w, tr("ui_006_enter_the_password_to_save"), true),
            url: field(cx, w, "https://", false),
            tags: field(cx, w, tr("ui_tags_hint"), false),
            search: field(cx, w, tr("ui_007_search_name_username_or_url"), false),
            notes: cx.new(|cx| {
                TextareaState::new(w, cx)
                    .placeholder(tr("ui_008_add_a_note_about_this_password"))
                    .context_menu(false)
            }),
        }
    }
    fn retranslate(&self, create: bool, w: &mut Window, cx: &mut App) {
        self.master.update(cx, |s, cx| {
            s.set_placeholder(tr(if create { "ui_unlock_password_hint_create" } else { "ui_080_master_password" }), w, cx)
        });
        self.confirm.update(cx, |s, cx| {
            s.set_placeholder(tr("ui_102_confirm_master_password"), w, cx)
        });
        self.old.update(cx, |s, cx| {
            s.set_placeholder(tr("ui_003_current_master_password"), w, cx)
        });
        self.title.update(cx, |s, cx| {
            s.set_placeholder(tr("ui_004_e_g_github_email_home_wi_fi"), w, cx)
        });
        self.user.update(cx, |s, cx| {
            s.set_placeholder(tr("ui_005_email_phone_number_or_username"), w, cx)
        });
        self.password.update(cx, |s, cx| {
            s.set_placeholder(tr("ui_006_enter_the_password_to_save"), w, cx)
        });
        self.search.update(cx, |s, cx| {
            s.set_placeholder(tr("ui_007_search_name_username_or_url"), w, cx)
        });
        self.tags
            .update(cx, |s, cx| s.set_placeholder(tr("ui_tags_hint"), w, cx));
        self.notes.update(cx, |s, cx| {
            s.set_placeholder(tr("ui_008_add_a_note_about_this_password"), w, cx)
        });
    }
    fn clear(&self, w: &mut Window, cx: &mut App) {
        for f in [
            &self.master,
            &self.confirm,
            &self.old,
            &self.title,
            &self.user,
            &self.password,
            &self.url,
            &self.tags,
            &self.search,
        ] {
            f.update(cx, |s, cx| s.set_value("", w, cx));
        }
        self.notes.update(cx, |s, cx| s.set_value("", w, cx));
        for f in [&self.master, &self.confirm, &self.old, &self.password] {
            f.update(cx, |s, cx| s.set_masked(true, w, cx));
        }
    }
}
enum Outcome {
    Opened,
    Saved,
    Exported,
    Changed,
    Verified(Vec<u8>, Zeroizing<String>, usize),
    Restored,
}
type Job = Result<Outcome, String>;
struct Ui {
    engine: Arc<Mutex<Vault>>,
    fields: Inputs,
    screen: Screen,
    exists: bool,
    rows: Vec<Row>,
    selected: Option<Entry>,
    edit_id: Option<Uuid>,
    edit_tags: Vec<String>,
    favorites: bool,
    selected_tag: Option<String>,
    sort: SortOrder,
    window_pref_dir: Option<PathBuf>,
    dirty: bool,
    busy: bool,
    pending_lock: bool,
    status: String,
    error: bool,
    last_activity: Instant,
    idle_seconds: u64,
    reveal_until: Option<Instant>,
    clipboard: Option<(u32, Instant)>,
    import: Option<Vec<u8>>,
    _subscriptions: Vec<Subscription>,
    _timer: Option<Task<()>>,
    worker: Option<Task<()>>,
    file_picker: Option<Task<()>>,
    focus: FocusHandle,
    pending_select: Option<Uuid>,
    #[cfg(feature = "ui-review")]
    review: Option<(PathBuf, usize, Instant)>,
}
impl Ui {
    fn new(engine: Arc<Mutex<Vault>>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let exists = engine.lock().unwrap().exists();
        let fields = Inputs::new(!exists, w, cx);
        let mut subs = vec![];
        for f in [
            &fields.master,
            &fields.confirm,
            &fields.old,
            &fields.title,
            &fields.user,
            &fields.password,
            &fields.url,
            &fields.search,
        ] {
            subs.push(cx.subscribe_in(f, w, |s, _, ev, w, cx| {
                s.last_activity = Instant::now();
                if matches!(ev, InputEvent::Change) {
                    if s.screen == Screen::Locked && s.error { s.status.clear(); s.error = false; }
                    if s.screen == Screen::Edit {
                        s.dirty = true;
                    }
                    cx.notify();
                }
                if matches!(ev, InputEvent::PressEnter { .. })
                    && matches!(s.screen, Screen::Locked | Screen::Change | Screen::Import)
                {
                    s.submit(w, cx);
                }
            }));
        }
        subs.push(cx.subscribe_in(&fields.tags, w, |s, _, ev, w, cx| {
            s.last_activity = Instant::now();
            match ev {
                InputEvent::Change => {
                    let raw = s.fields.tags.read(cx).value().to_string();
                    if raw.contains(',') || raw.contains('，') {
                        s.commit_tag_input(w, cx);
                    } else if s.screen == Screen::Edit {
                        s.dirty = true;
                        cx.notify();
                    }
                }
                InputEvent::PressEnter { .. } if s.screen == Screen::Edit => {
                    s.commit_tag_input(w, cx);
                }
                _ => {}
            }
        }));
        subs.push(cx.subscribe_in(&fields.notes, w, |s, _, ev, _, cx| {
            s.last_activity = Instant::now();
            if matches!(ev, InputEvent::Change) {
                s.dirty = true;
                cx.notify();
            }
        }));
        fields.master.focus_handle(cx).focus(w, cx);
        let timer = cx.spawn_in(w, async move |view, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(500))
                .await;
            if view.update_in(cx, |s, w, cx| s.tick(w, cx)).is_err() {
                break;
            }
        });
        let weak = cx.weak_entity();
        w.on_window_should_close(cx, move |w, cx| {
            weak.update(cx, |s, cx| {
                if s.busy {
                    s.message(
                        tr("ui_009_finishing_encryption_please_wait_before_cl"),
                        false,
                        cx,
                    );
                    false
                } else if s.dirty {
                    s.navigate(Nav::Quit, w, cx);
                    false
                } else {
                    if let Some(dir) = &s.window_pref_dir {
                        save_window_size(dir, w.bounds().size);
                    }
                    s.engine.lock().unwrap().lock();
                    true
                }
            })
            .unwrap_or(true)
        });
        Self {
            engine,
            fields,
            screen: Screen::Locked,
            exists,
            rows: vec![],
            selected: None,
            edit_id: None,
            edit_tags: vec![],
            favorites: false,
            selected_tag: None,
            sort: SortOrder::Added,
            window_pref_dir: None,
            dirty: false,
            busy: false,
            pending_lock: false,
            status: String::new(),
            error: false,
            last_activity: Instant::now(),
            idle_seconds: 300,
            reveal_until: None,
            clipboard: None,
            import: None,
            _subscriptions: subs,
            _timer: Some(timer),
            worker: None,
            file_picker: None,
            focus: cx.focus_handle(),
            pending_select: None,
            #[cfg(feature = "ui-review")]
            review: None,
        }
    }
    fn message(&mut self, text: impl Into<String>, error: bool, cx: &mut Context<Self>) {
        self.status = language::error(text.into());
        self.error = error;
        cx.notify();
    }
    fn value(f: &Entity<InputState>, cx: &App) -> Zeroizing<String> {
        Zeroizing::new(f.read(cx).value().to_string())
    }
    fn set(f: &Entity<InputState>, value: impl Into<SharedString>, w: &mut Window, cx: &mut App) {
        f.update(cx, |s, cx| s.set_value(value.into(), w, cx));
    }
    fn refresh(&mut self) {
        let v = self.engine.lock().unwrap();
        self.rows = v
            .entries()
            .unwrap_or_default()
            .iter()
            .map(|e| Row {
                id: e.id,
                title: e.title.clone(),
                user: e.username.clone(),
                url: e.url.clone(),
                notes: e.notes.clone(),
                tags: e.tags.clone(),
                favorite: e.favorite,
                updated_at: e.updated_at,
            })
            .collect();
        if let Some(tag) = &self.selected_tag {
            let lower = tag.to_lowercase();
            let exists = self
                .rows
                .iter()
                .any(|r| r.tags.iter().any(|t| t.to_lowercase() == lower));
            if !exists {
                self.selected_tag = None;
            }
        }
        let id = self
            .selected
            .as_ref()
            .map(|e| e.id)
            .or_else(|| self.rows.first().map(|e| e.id));
        self.selected = id
            .and_then(|id| v.get(id).ok())
            .or_else(|| v.entries().ok().and_then(|entries| entries.first()))
            .cloned();
        self.exists = v.exists();
    }
    fn all_tags(&self) -> Vec<(String, usize)> {
        let mut counts: Vec<(String, String, usize)> = Vec::new();
        for row in &self.rows {
            for tag in &row.tags {
                let lower = tag.to_lowercase();
                if let Some(item) = counts.iter_mut().find(|(k, _, _)| *k == lower) {
                    item.2 += 1;
                } else {
                    counts.push((lower, tag.clone(), 1));
                }
            }
        }
        counts.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
        counts.into_iter().map(|(_, label, n)| (label, n)).collect()
    }
    fn split_tag_tokens(raw: &str) -> Vec<String> {
        raw.split([',', '，'])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    }
    fn commit_tag_input(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let raw = self.fields.tags.read(cx).value().to_string();
        let tokens = Self::split_tag_tokens(&raw);
        if tokens.is_empty() {
            Self::set(&self.fields.tags, "", w, cx);
            return;
        }
        let mut combined = self.edit_tags.clone();
        combined.extend(tokens);
        match vault_core::normalize_tags(combined) {
            Ok(tags) => {
                self.edit_tags = tags;
                Self::set(&self.fields.tags, "", w, cx);
                self.dirty = true;
                self.status.clear();
                self.error = false;
                cx.notify();
            }
            Err(e) => self.message(e.to_string(), true, cx),
        }
    }
    fn add_existing_tag(&mut self, tag: String, cx: &mut Context<Self>) {
        let mut combined = self.edit_tags.clone();
        combined.push(tag);
        match vault_core::normalize_tags(combined) {
            Ok(tags) => {
                self.edit_tags = tags;
                self.dirty = true;
                self.status.clear();
                self.error = false;
                cx.notify();
            }
            Err(e) => self.message(e.to_string(), true, cx),
        }
    }
    fn remove_edit_tag(&mut self, tag: &str, cx: &mut Context<Self>) {
        let lower = tag.to_lowercase();
        self.edit_tags.retain(|t| t.to_lowercase() != lower);
        self.dirty = true;
        cx.notify();
    }
    fn run<F>(&mut self, work: F, w: &mut Window, cx: &mut Context<Self>)
    where
        F: FnOnce(&mut Vault) -> Job + Send + 'static,
    {
        if self.busy {
            return;
        }
        self.busy = true;
        self.reveal_until = None;
        self.message(tr("ui_010_processing_the_local_encrypted_file"), false, cx);
        let engine = self.engine.clone();
        self.worker = Some(cx.spawn_in(w, async move |view, cx| {
            let result = cx
                .background_spawn(async move {
                    match engine.lock() {
                        Ok(mut v) => work(&mut v),
                        Err(_) => {
                            Err(tr("ui_011_vault_state_is_unavailable_restart_the_app").into())
                        }
                    }
                })
                .await;
            let _ = view.update_in(cx, move |s, w, cx| s.finish(result, w, cx));
        }));
    }
    fn finish(&mut self, result: Job, w: &mut Window, cx: &mut Context<Self>) {
        self.busy = false;
        self.last_activity = Instant::now();
        if self.pending_lock {
            self.pending_lock = false;
            self.lock(w, cx);
            return;
        }
        match result {
            Err(e) => {
                self.pending_select = None;
                self.message(e, true, cx)
            }
            Ok(Outcome::Changed) => {
                self.lock(w, cx);
                self.message(
                    tr("ui_012_master_password_changed_unlock_with_the_ne"),
                    false,
                    cx,
                );
            }
            Ok(Outcome::Exported) => self.message(
                tr("ui_013_encrypted_backup_exported_windows_and_andr"),
                false,
                cx,
            ),
            Ok(Outcome::Verified(bytes, password, count)) => {
                self.status.clear();
                let weak = cx.weak_entity();
                let pending = Arc::new(Mutex::new(Some((bytes, password))));
                w.open_dialog(cx, move |d, _, _| {
                    let weak = weak.clone();
                    let pending = pending.clone();
                    d.title(tr("ui_014_restore_this_vault"))
                        .centered()
                        .w(px(480.))
                        .child(
                            div()
                                .v_flex()
                                .gap_3()
                                .child(tx(
                                    "ui_015_verified_count_passwords",
                                    &[("count", count.to_string())],
                                ))
                                .child(muted(tr(
                                    "ui_016_import_replaces_all_local_records_without",
                                ))),
                        )
                        .footer({
                            let weak = weak.clone();
                            let pending = pending.clone();
                            div().h_flex().gap_3().justify_end().children(vec![
                                Button::new("cancel-restore")
                                    .label(tr("ui_017_cancel"))
                                    .on_click(|_, w, cx| w.close_dialog(cx)),
                                Button::new("restore-confirm")
                                    .primary()
                                    .label(tr("ui_018_restore"))
                                    .on_click(move |_, w, cx| {
                                        w.close_dialog(cx);
                                        if let Some((b, p)) = pending.lock().unwrap().take() {
                                            let _ = weak.update(cx, |s, cx| {
                                                s.run(
                                                    move |v| {
                                                        v.import_bytes(&b, &p)
                                                            .map(|_| Outcome::Restored)
                                                            .map_err(|e| e.to_string())
                                                    },
                                                    w,
                                                    cx,
                                                )
                                            });
                                        }
                                    }),
                            ])
                        })
                });
                cx.notify();
            }
            Ok(_) => {
                self.screen = Screen::Main;
                self.dirty = false;
                self.edit_id = None;
                self.edit_tags.clear();
                self.import = None;
                self.fields.clear(w, cx);
                if let Some(id) = self.pending_select.take() {
                    self.selected = self.engine.lock().unwrap().get(id).ok().cloned();
                }
                self.refresh();
                self.message(tr("ui_019_saved_securely_on_this_device"), false, cx);
            }
        }
    }
    fn lock(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        // Dropping the receiver cancels the native dialog and discards late selections.
        self.file_picker = None;
        w.close_all_dialogs(cx);
        if let Some((sequence, _)) = self.clipboard.take() {
            platform::clear_clipboard(sequence);
        }
        self.pending_lock = self.busy;
        if !self.busy {
            self.engine.lock().unwrap().lock();
        }
        self.screen = Screen::Locked;
        self.selected = None;
        self.rows.clear();
        self.import = None;
        self.edit_id = None;
        self.edit_tags.clear();
        self.selected_tag = None;
        self.favorites = false;
        self.dirty = false;
        self.reveal_until = None;
        self.fields.clear(w, cx);
        self.fields.retranslate(!self.exists, w, cx);
        self.fields.master.focus_handle(cx).focus(w, cx);
        self.pending_select = None;
        self.status.clear();
        self.error = false;
        cx.notify();
    }
    fn tick(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if platform::take_system_lock()
            || (self.screen != Screen::Locked
                && self.last_activity.elapsed().as_secs() >= self.idle_seconds)
        {
            self.lock(w, cx);
        }
        if self.reveal_until.is_some_and(|t| Instant::now() >= t) {
            self.reveal_until = None;
            cx.notify();
        }
        if let Some((seq, t)) = self.clipboard {
            if Instant::now() >= t {
                platform::clear_clipboard(seq);
                self.clipboard = None;
            }
        }
        #[cfg(feature = "ui-review")]
        self.review_step(w, cx);
    }
    fn submit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        match self.screen {
            Screen::Locked => {
                let p = Self::value(&self.fields.master, cx);
                let create = !self.exists;
                if create && *p != *Self::value(&self.fields.confirm, cx) {
                    self.message(tr("ui_020_the_master_passwords_do_not_match"), true, cx);
                    return;
                }
                self.run(
                    move |v| {
                        (if create { v.create(&p) } else { v.unlock(&p) })
                            .map(|_| Outcome::Opened)
                            .map_err(|e| e.to_string())
                    },
                    w,
                    cx,
                );
            }
            Screen::Edit => {
                let mut combined_tags = self.edit_tags.clone();
                combined_tags.extend(Self::split_tag_tokens(&self.fields.tags.read(cx).value()));
                let tags = match vault_core::normalize_tags(combined_tags) {
                    Ok(tags) => tags,
                    Err(e) => {
                        self.message(e.to_string(), true, cx);
                        return;
                    }
                };
                let entry = Entry::new(
                    Self::value(&self.fields.title, cx).to_string(),
                    Self::value(&self.fields.user, cx).to_string(),
                    Self::value(&self.fields.password, cx).to_string(),
                    Self::value(&self.fields.url, cx).to_string(),
                    self.fields.notes.read(cx).value().to_string(),
                );
                match entry {
                    Err(e) => self.message(e.to_string(), true, cx),
                    Ok(mut e) => {
                        e.tags = tags;
                        if let Some(id) = self.edit_id {
                            e.id = id;
                            e.favorite = self.selected.as_ref().is_some_and(|e| e.favorite);
                        }
                        self.pending_select = Some(e.id);
                        self.run(
                            move |v| v.put(e).map(|_| Outcome::Saved).map_err(|e| e.to_string()),
                            w,
                            cx,
                        );
                    }
                }
            }
            Screen::Change => {
                let old = Self::value(&self.fields.old, cx);
                let new = Self::value(&self.fields.master, cx);
                if *new != *Self::value(&self.fields.confirm, cx) {
                    self.message(tr("ui_021_the_new_master_passwords_do_not_match"), true, cx);
                    return;
                }
                self.run(
                    move |v| {
                        v.change_master(&old, &new)
                            .map(|_| Outcome::Changed)
                            .map_err(|e| e.to_string())
                    },
                    w,
                    cx,
                );
            }
            Screen::Import => {
                let p = Self::value(&self.fields.master, cx);
                if let Some(b) = self.import.clone() {
                    self.run(
                        move |_| {
                            Vault::verify_import(&b, &p)
                                .map(|n| Outcome::Verified(b, p, n))
                                .map_err(|e| e.to_string())
                        },
                        w,
                        cx,
                    );
                }
            }
            _ => {}
        }
    }
    fn navigate(&mut self, nav: Nav, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if self.dirty {
            let weak = cx.weak_entity();
            w.open_dialog(cx, move |d, _, _| {
                let weak = weak.clone();
                d.title(tr("ui_022_discard_unsaved_changes"))
                    .centered()
                    .w(px(430.))
                    .child(muted(tr("ui_023_your_unsaved_edits_will_be_cleared")))
                    .footer({
                        let weak = weak.clone();
                        let nav = nav.clone();
                        div().h_flex().gap_3().justify_end().children(vec![
                            Button::new("keep-editing")
                                .label(tr("ui_024_keep_editing"))
                                .on_click(|_, w, cx| w.close_dialog(cx)),
                            Button::new("discard")
                                .danger()
                                .label(tr("ui_025_discard_changes"))
                                .on_click(move |_, w, cx| {
                                    w.close_dialog(cx);
                                    let nav = nav.clone();
                                    let _ = weak.update(cx, |s, cx| {
                                        s.dirty = false;
                                        s.go(nav, w, cx);
                                    });
                                }),
                        ])
                    })
            });
        } else {
            self.go(nav, w, cx)
        }
    }
    fn go(&mut self, nav: Nav, w: &mut Window, cx: &mut Context<Self>) {
        self.last_activity = Instant::now();
        self.focus.focus(w, cx);
        self.status.clear();
        self.reveal_until = None;
        match nav {
            Nav::Quit => {
                if let Some(dir) = &self.window_pref_dir {
                    save_window_size(dir, w.bounds().size);
                }
                self.engine.lock().unwrap().lock();
                cx.quit();
                return;
            }
            Nav::All | Nav::Favorites => {
                self.favorites = matches!(nav, Nav::Favorites);
                self.selected_tag = None;
                self.screen = Screen::Main;
            }
            Nav::Tag(tag) => {
                self.favorites = false;
                self.selected_tag = Some(tag);
                self.screen = Screen::Main;
            }
            Nav::Settings => self.screen = Screen::Settings,
            Nav::New | Nav::Edit => {
                let edit = matches!(nav, Nav::Edit);
                self.fields.clear(w, cx);
                self.edit_tags.clear();
                self.edit_id = if edit {
                    self.selected.as_ref().map(|e| e.id)
                } else {
                    None
                };
                if edit {
                    if let Some(e) = &self.selected {
                        Self::set(&self.fields.title, e.title.clone(), w, cx);
                        Self::set(&self.fields.user, e.username.clone(), w, cx);
                        Self::set(&self.fields.password, e.password.clone(), w, cx);
                        Self::set(&self.fields.url, e.url.clone(), w, cx);
                        self.edit_tags = e.tags.clone();
                        self.fields
                            .notes
                            .update(cx, |s, cx| s.set_value(e.notes.clone(), w, cx));
                    }
                } else if let Some(tag) = &self.selected_tag {
                    self.edit_tags.push(tag.clone());
                }
                self.screen = Screen::Edit;
                self.dirty = false;
                self.fields.title.focus_handle(cx).focus(w, cx);
            }
            Nav::Cancel => {
                self.fields.clear(w, cx);
                self.edit_tags.clear();
                self.import = None;
                self.screen = if self.engine.lock().unwrap().is_unlocked() {
                    Screen::Main
                } else {
                    Screen::Locked
                };
                self.dirty = false;
            }
        }
        cx.notify();
    }
    fn select(&mut self, id: Uuid, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.selected = self.engine.lock().unwrap().get(id).ok().cloned();
        self.reveal_until = None;
        self.last_activity = Instant::now();
        cx.notify();
    }
    fn favorite(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(mut e) = self.selected.clone() {
            e.favorite = !e.favorite;
            self.run(
                move |v| v.put(e).map(|_| Outcome::Saved).map_err(|e| e.to_string()),
                w,
                cx,
            )
        }
    }
    fn copy(&mut self, password: bool, cx: &mut Context<Self>) {
        let result = self
            .selected
            .as_ref()
            .map(|e| platform::copy(if password { &e.password } else { &e.username }));
        match result {
            Some(Ok(seq)) => {
                self.clipboard = Some((seq, Instant::now() + Duration::from_secs(30)));
                self.message(
                    tr("ui_026_copied_the_app_will_try_to_clear_its_own_c"),
                    false,
                    cx,
                )
            }
            Some(Err(e)) => self.message(e, true, cx),
            _ => {}
        }
    }
    fn copy_input_selection(&mut self, w: &mut Window, cx: &mut Context<Self>) -> (bool, bool) {
        if self.busy {
            return (true, false);
        }
        for field in [
            &self.fields.master,
            &self.fields.confirm,
            &self.fields.old,
            &self.fields.password,
        ] {
            if field.focus_handle(cx).is_focused(w) {
                return (true, false);
            }
        }
        let mut selection = None;
        for field in [
            &self.fields.title,
            &self.fields.user,
            &self.fields.url,
            &self.fields.tags,
            &self.fields.search,
        ] {
            if field.focus_handle(cx).is_focused(w) {
                selection = Some(Zeroizing::new(field.read(cx).selected_text().to_string()));
                break;
            }
        }
        if self.fields.notes.focus_handle(cx).is_focused(w) {
            selection = Some(Zeroizing::new(
                self.fields.notes.read(cx).selected_text().to_string(),
            ));
        }
        let Some(text) = selection else {
            return (false, false);
        };
        if text.is_empty() {
            return (true, false);
        }
        match platform::copy(&text) {
            Ok(seq) => {
                self.clipboard = Some((seq, Instant::now() + Duration::from_secs(30)));
                (true, true)
            }
            Err(error) => {
                self.message(error, true, cx);
                (true, false)
            }
        }
    }

    fn delete(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(e) = &self.selected else { return };
        let id = e.id;
        let title = tx("ui_027_delete_name", &[("name", e.title.clone())]);
        let weak = cx.weak_entity();
        w.open_dialog(cx, move |d, _, _| {
            let weak = weak.clone();
            d.title(title.clone())
                .centered()
                .w(px(450.))
                .child(muted(tr(
                    "ui_028_this_deletes_the_local_record_older_encryp",
                )))
                .footer({
                    let weak = weak.clone();
                    div().h_flex().gap_3().justify_end().children(vec![
                        Button::new("cancel-delete")
                            .label(tr("ui_017_cancel"))
                            .on_click(|_, w, cx| w.close_dialog(cx)),
                        Button::new("confirm-delete")
                            .danger()
                            .label(tr("ui_029_delete"))
                            .on_click(move |_, w, cx| {
                                w.close_dialog(cx);
                                let _ = weak.update(cx, |s, cx| {
                                    s.selected = None;
                                    s.run(
                                        move |v| {
                                            v.delete(id)
                                                .map(|_| Outcome::Saved)
                                                .map_err(|e| e.to_string())
                                        },
                                        w,
                                        cx,
                                    )
                                });
                            }),
                    ])
                })
        });
    }
    fn import_file(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.choose_file(false, w, cx);
    }
    fn export(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.choose_file(true, w, cx);
    }
    fn choose_file(&mut self, save: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.file_picker.is_some() {
            return;
        }
        // Never run a Win32 modal loop inside an entity/event callback: owner
        // messages would re-enter GPUI while its mutable UI borrow is live.
        // GPUI runs native dialogs on an STA thread and keeps the UI loop free.
        let selection: std::pin::Pin<
            Box<dyn std::future::Future<Output = anyhow::Result<Option<PathBuf>>>>,
        > = if save {
            let response = cx.prompt_for_new_path(
                std::path::Path::new(""),
                Some("hexa-backup.pvault"),
            );
            Box::pin(async move { response.await? })
        } else {
            let response = cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: None,
            });
            Box::pin(async move {
                Ok(response.await??.and_then(|paths| paths.into_iter().next()))
            })
        };
        self.file_picker = Some(cx.spawn_in(w, async move |view, cx| {
            let result = selection.await;
            let _ = view.update_in(cx, move |s, w, cx| {
                s.file_picker = None;
                s.last_activity = Instant::now();
                match result {
                    Ok(Some(mut path)) if save => {
                        if path.extension().is_none() {
                            path.set_extension("pvault");
                        }
                        s.run(
                            move |v| {
                                let b = v.export_bytes().map_err(|e| e.to_string())?;
                                vault_core::export_file(&path, &b)
                                    .map(|_| Outcome::Exported)
                                    .map_err(|e| e.to_string())
                            },
                            w,
                            cx,
                        );
                    }
                    Ok(Some(path)) => match vault_core::read_bounded(&path) {
                        Ok(b) => {
                            s.fields.clear(w, cx);
                            s.import = Some(b);
                            s.screen = Screen::Import;
                            s.status.clear();
                            cx.notify();
                        }
                        Err(e) => s.message(e.to_string(), true, cx),
                    },
                    Ok(None) => {} // User cancellation is not an error.
                    Err(e) => s.message(e.to_string(), true, cx),
                }
            });
        }));
    }
    fn sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let total_count = self.rows.len();
        let fav_count = self.rows.iter().filter(|r| r.favorite).count();
        let tags = self.all_tags();
        let has_tags = !tags.is_empty();
        let selected_tag_lower = self.selected_tag.as_ref().map(|t| t.to_lowercase());
        div()
            .v_flex()
            .w(px(216.))
            .flex_shrink_0()
            .h_full()
            .bg(rgb(0xf1f5ed))
            .border_r_1()
            .border_color(rgb(LINE))
            .px_5()
            .pt_7()
            .pb_4()
            .child(logo())
            .child(
                div()
                    .mt(px(36.))
                    .mb_3()
                    .px_3()
                    .text_size(px(11.))
                    .text_color(rgb(MUTED))
                    .child(tr("ui_030_my_vault")),
            )
            .child(self.nav_button(
                "all",
                tr("ui_031_all_passwords"),
                IconName::LayoutDashboard,
                !self.favorites && self.selected_tag.is_none() && self.screen == Screen::Main,
                Some(total_count),
                Nav::All,
                cx,
            ))
            .child(self.nav_button(
                "favorites",
                tr("ui_032_favorites"),
                IconName::Star,
                self.favorites && self.selected_tag.is_none() && self.screen == Screen::Main,
                Some(fav_count),
                Nav::Favorites,
                cx,
            ))
            .when(has_tags, |d| {
                d.child(
                    div()
                        .mt_4()
                        .mb_2()
                        .px_3()
                        .text_size(px(11.))
                        .text_color(rgb(MUTED))
                        .child(tr("ui_tags")),
                )
                .child(
                    div()
                        .id("sidebar-tags")
                        .v_flex()
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .gap_1()
                        .children(tags.into_iter().enumerate().map(|(idx, (tag, count))| {
                            let active = self.screen == Screen::Main
                                && selected_tag_lower
                                    .as_deref()
                                    .is_some_and(|s| s == tag.to_lowercase());
                            let nav_tag = tag.clone();
                            div()
                                .h_flex()
                                .items_center()
                                .rounded_lg()
                                .when(active, |d| d.bg(rgb(0xe0ebda)))
                                .child(
                                    Button::new(SharedString::from(format!("sidebar-tag-{idx}")))
                                        .ghost()
                                        .small()
                                        .label(format!("# {tag}"))
                                        .flex_1()
                                        .justify_start()
                                        .disabled(self.busy)
                                        .on_click(cx.listener(move |s, _, w, cx| {
                                            s.navigate(Nav::Tag(nav_tag.clone()), w, cx)
                                        })),
                                )
                                .child(
                                    div()
                                        .pr_3()
                                        .text_size(px(10.))
                                        .text_color(rgb(MUTED))
                                        .child(count.to_string()),
                                )
                        })),
                )
            })
            .when(!has_tags, |d| d.child(div().flex_1()))
            .child(self.nav_button(
                "settings",
                tr("ui_033_settings"),
                IconName::Settings,
                self.screen == Screen::Settings,
                None,
                Nav::Settings,
                cx,
            ))
            .child(
                Button::new("lock")
                    .ghost()
                    .label(tr("ui_034_lock_vault"))
                    .icon(IconName::Lock)
                    .w_full()
                    .justify_start()
                    .mt_2()
                    .on_click(cx.listener(|s, _, w, cx| s.lock(w, cx))),
            )
            .child(
                div()
                    .border_t_1()
                    .border_color(rgb(0xdde5d6))
                    .mt_5()
                    .pt_4()
                    .px_2()
                    .h_flex()
                    .gap_2()
                    .items_center()
                    .text_size(px(10.))
                    .text_color(rgb(MUTED))
                    .child(div().size(px(5.)).rounded_full().bg(rgb(0x76a06a)))
                    .child(tr("ui_035_offline_vault_unlocked")),
            )
            .into_any_element()
    }
    fn nav_button(
        &self,
        id: &'static str,
        title: &'static str,
        icon: IconName,
        active: bool,
        count: Option<usize>,
        nav: Nav,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .h_flex()
            .items_center()
            .rounded_lg()
            .mb_1()
            .when(active, |d| d.bg(rgb(0xe0ebda)))
            .child(
                Button::new(id)
                    .ghost()
                    .label(title)
                    .icon(icon)
                    .flex_1()
                    .justify_start()
                    .disabled(self.busy)
                    .on_click(cx.listener(move |s, _, w, cx| s.navigate(nav.clone(), w, cx))),
            )
            .when_some(count, |d, n| {
                d.child(
                    div()
                        .pr_3()
                        .text_size(px(10.))
                        .text_color(rgb(MUTED))
                        .child(n.to_string()),
                )
            })
            .into_any_element()
    }
    fn list(&self, cx: &mut Context<Self>) -> AnyElement {
        let query = self.fields.search.read(cx).value().to_lowercase();
        let selected_tag_lower = self.selected_tag.as_ref().map(|t| t.to_lowercase());
        let mut rows: Vec<_> = self
            .rows
            .iter()
            .filter(|r| {
                let matches_scope = if let Some(tag) = selected_tag_lower.as_deref() {
                    r.tags.iter().any(|t| t.to_lowercase() == tag)
                } else {
                    !self.favorites || r.favorite
                };
                if !matches_scope {
                    return false;
                }
                if query.is_empty() {
                    return true;
                }
                r.title.to_lowercase().contains(&query)
                    || r.user.to_lowercase().contains(&query)
                    || r.url.to_lowercase().contains(&query)
                    || r.notes.to_lowercase().contains(&query)
                    || r.tags.iter().any(|t| t.to_lowercase().contains(&query))
            })
            .collect();
        match self.sort {
            SortOrder::Added => {}
            SortOrder::Updated => rows.sort_by(|a, b| b.updated_at.cmp(&a.updated_at)),
            SortOrder::Name => rows.sort_by(|a, b| {
                a.title
                    .to_lowercase()
                    .cmp(&b.title.to_lowercase())
                    .then_with(|| a.title.cmp(&b.title))
            }),
        }
        let list_title = if let Some(tag) = &self.selected_tag {
            format!("#{tag}")
        } else if self.favorites {
            tr("ui_032_favorites").into()
        } else {
            tr("ui_031_all_passwords").into()
        };
        let list = div()
            .id("records")
            .v_flex()
            .gap_1()
            .px_3()
            .pb_4()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .children(rows.iter().map(|r| {
                let id = r.id;
                let active = self.selected.as_ref().is_some_and(|e| e.id == id);
                let visible_tags: Vec<String> = r.tags.iter().take(3).cloned().collect();
                let extra_tags = r.tags.len().saturating_sub(3);
                div()
                    .id(SharedString::from(id.to_string()))
                    .h_flex()
                    .items_center()
                    .gap_3()
                    .p_3()
                    .rounded_lg()
                    .cursor_pointer()
                    .border_1()
                    .border_color(if active { rgb(0xdde8d5) } else { rgb(0xfafcf8) })
                    .bg(if active { rgb(SOFT) } else { rgb(0xfafcf8) })
                    .hover(|d| d.bg(rgb(SOFT)))
                    .on_click(cx.listener(move |s, _, _, cx| s.select(id, cx)))
                    .child(avatar(&r.title, 40.))
                    .child(
                        div()
                            .v_flex()
                            .gap_1()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_ellipsis()
                                    .child(r.title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(MUTED))
                                    .text_ellipsis()
                                    .child(if r.user.is_empty() {
                                        tr("ui_036_no_username").into()
                                    } else {
                                        r.user.clone()
                                    }),
                            )
                            .when(!visible_tags.is_empty(), |d| {
                                d.child(
                                    div()
                                        .h_flex()
                                        .flex_wrap()
                                        .gap_1()
                                        .pt(px(2.))
                                        .children(visible_tags.into_iter().map(|tag| {
                                            div()
                                                .px(px(6.))
                                                .py(px(1.))
                                                .rounded_full()
                                                .bg(rgb(0xe8f0e2))
                                                .text_size(px(10.))
                                                .text_color(rgb(GREEN))
                                                .child(format!("#{tag}"))
                                        }))
                                        .when(extra_tags > 0, |d| {
                                            d.child(
                                                div()
                                                    .px(px(5.))
                                                    .py(px(1.))
                                                    .text_size(px(10.))
                                                    .text_color(rgb(MUTED))
                                                    .child(format!("+{extra_tags}")),
                                            )
                                        }),
                                )
                            }),
                    )
                    .when(r.favorite, |d| {
                        d.child(Icon::new(IconName::Star).size_3().text_color(rgb(0x8a9e7f)))
                    })
            }))
            .when(rows.is_empty(), |d| {
                d.child(
                    div()
                        .py_12()
                        .px_4()
                        .text_size(px(12.))
                        .text_color(rgb(MUTED))
                        .child(if query.is_empty() && self.selected_tag.is_none() {
                            tr("ui_037_no_records_yet_use_to_add_one")
                        } else {
                            tr("ui_038_no_matching_passwords")
                        }),
                )
            });
        div()
            .v_flex()
            .w(px(322.))
            .min_w(px(260.))
            .h_full()
            .flex_shrink_0()
            .bg(rgb(0xfafcf8))
            .border_r_1()
            .border_color(rgb(LINE))
            .child(
                div()
                    .v_flex()
                    .px_6()
                    .pt_7()
                    .pb_5()
                    .child(kicker(tr("ui_your_private_collection")))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .mt_2()
                            .mb_5()
                            .child(heading(list_title, 24.))
                            .child(
                                Button::new("add")
                                    .primary()
                                    .icon(IconName::Plus)
                                    .disabled(self.busy)
                                    .on_click(
                                        cx.listener(|s, _, w, cx| s.navigate(Nav::New, w, cx)),
                                    ),
                            ),
                    )
                    .child(
                        Input::new(&self.fields.search)
                            .prefix(Icon::new(IconName::Search).size_4())
                            .disabled(self.busy),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .px_6()
                    .pb_3()
                    .items_center()
                    .justify_between()
                    .text_size(px(10.))
                    .text_color(rgb(MUTED))
                    .child(tx(
                        "ui_039_count_passwords",
                        &[("count", rows.len().to_string())],
                    ))
                    .child(
                        Button::new("sort-toggle")
                            .ghost()
                            .xsmall()
                            .label(self.sort.label())
                            .disabled(self.busy)
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.sort = s.sort.next();
                                s.last_activity = Instant::now();
                                cx.notify();
                            })),
                    ),
            )
            .child(list)
            .into_any_element()
    }
    fn detail(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(e) = &self.selected else {
            return div()
                .v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap_4()
                .child(
                    Icon::new(IconName::ShieldCheck)
                        .size_12()
                        .text_color(rgb(0xb6c7ac)),
                )
                .child(muted(tr(
                    "ui_041_choose_a_record_to_view_or_add_your_first",
                )))
                .into_any_element();
        };
        div()
            .v_flex()
            .size_full()
            .child(
                div()
                    .h_flex()
                    .h(px(76.))
                    .flex_shrink_0()
                    .px_8()
                    .items_center()
                    .justify_between()
                    .child(kicker(tr("ui_042_my_vault_all_passwords")))
                    .child(
                        div()
                            .h_flex()
                            .gap_1()
                            .items_center()
                            .child(pill(tr("ui_043_saved_locally")))
                            .child(
                                Button::new("star")
                                    .ghost()
                                    .icon(IconName::Star)
                                    .tooltip(if e.favorite {
                                        tr("ui_044_remove_favorite")
                                    } else {
                                        tr("ui_045_favorite")
                                    })
                                    .disabled(self.busy)
                                    .on_click(cx.listener(|s, _, w, cx| s.favorite(w, cx))),
                            )
                            .child(
                                Button::new("edit")
                                    .ghost()
                                    .icon(IconName::SquarePen)
                                    .tooltip(tr("ui_046_edit_password"))
                                    .disabled(self.busy)
                                    .on_click(
                                        cx.listener(|s, _, w, cx| s.navigate(Nav::Edit, w, cx)),
                                    ),
                            ),
                    ),
            )
            .child(
                div()
                    .id("detail-scroll")
                    .v_flex()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_10()
                    .pt_3()
                    .pb_6()
                    .gap_7()
                    .child(
                        div()
                            .h_flex()
                            .gap_5()
                            .items_center()
                            .child(avatar(&e.title, 62.))
                            .child(
                                div()
                                    .v_flex()
                                    .gap_2()
                                    .child(heading(e.title.clone(), 28.))
                                    .child(div().text_size(px(12.)).text_color(rgb(MUTED)).child(
                                        if e.url.is_empty() {
                                            tr("ui_047_private_record").into()
                                        } else {
                                            e.url
                                                .trim_start_matches("https://")
                                                .trim_start_matches("http://")
                                                .to_string()
                                        },
                                    ))
                                    .when(e.favorite || !e.tags.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .h_flex()
                                                .flex_wrap()
                                                .gap_2()
                                                .when(e.favorite, |d| {
                                                    d.child(pill(tr("ui_048_favorited")))
                                                })
                                                .children(e.tags.iter().enumerate().map(
                                                    |(idx, tag)| {
                                                        let nav_tag = tag.clone();
                                                        div()
                                                            .id(SharedString::from(format!(
                                                                "detail-tag-{idx}"
                                                            )))
                                                            .px_3()
                                                            .py_1()
                                                            .rounded_full()
                                                            .bg(rgb(0xe8f0e2))
                                                            .text_size(px(11.))
                                                            .text_color(rgb(GREEN))
                                                            .cursor_pointer()
                                                            .hover(|d| d.bg(rgb(0xdbe7d2)))
                                                            .on_click(cx.listener(
                                                                move |s, _, w, cx| {
                                                                    s.navigate(
                                                                        Nav::Tag(nav_tag.clone()),
                                                                        w,
                                                                        cx,
                                                                    )
                                                                },
                                                            ))
                                                            .child(format!("#{tag}"))
                                                    },
                                                )),
                                        )
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .v_flex()
                            .rounded_xl()
                            .border_1()
                            .border_color(rgb(LINE))
                            .overflow_hidden()
                            .child(self.detail_field(
                                tr("ui_049_username"),
                                e.username.clone(),
                                false,
                                true,
                                cx,
                            ))
                            .child(self.detail_field(
                                tr("ui_050_password"),
                                if self.reveal_until.is_some() {
                                    e.password.clone()
                                } else {
                                    "••••••••••••".into()
                                },
                                true,
                                true,
                                cx,
                            ))
                            .child(self.detail_field(
                                tr("ui_051_url"),
                                if e.url.is_empty() {
                                    tr("ui_052_not_set").into()
                                } else {
                                    e.url.clone()
                                },
                                false,
                                false,
                                cx,
                            )),
                    )
                    .child(
                        div()
                            .v_flex()
                            .gap_3()
                            .child(kicker(tr("ui_053_notes")))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(rgb(0x73816e))
                                    .line_height(px(25.))
                                    .child(if e.notes.is_empty() {
                                        tr("ui_054_no_notes").into()
                                    } else {
                                        e.notes.clone()
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .justify_between()
                            .border_t_1()
                            .border_color(rgb(LINE))
                            .pt_4()
                            .text_size(px(10.))
                            .text_color(rgb(0x9aa693))
                            .child(tr("ui_055_stored_only_on_this_device"))
                            .child(tr("ui_056_transfer_manually_with_encrypted_files")),
                    )
                    .child(
                        div().h_flex().justify_end().child(
                            Button::new("delete")
                                .ghost()
                                .small()
                                .label(tr("ui_057_delete_this_password"))
                                .text_color(rgb(0xaa6d5c))
                                .disabled(self.busy)
                                .on_click(cx.listener(|s, _, w, cx| s.delete(w, cx))),
                        ),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .justify_end()
                    .items_center()
                    .gap_2()
                    .px_8()
                    .py_4()
                    .text_size(px(10.))
                    .text_color(rgb(0x9daa94))
                    .child(Icon::new(IconName::Lock).size_3())
                    .child(tr("ui_058_no_account_needed_your_passwords_stay_your")),
            )
            .into_any_element()
    }
    fn detail_field(
        &self,
        label: &'static str,
        value: String,
        password: bool,
        copy: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .h_flex()
            .gap_3()
            .items_center()
            .justify_between()
            .px_5()
            .py_5()
            .when(label != tr("ui_051_url"), |d| {
                d.border_b_1().border_color(rgb(LINE))
            })
            .child(
                div()
                    .v_flex()
                    .gap_2()
                    .flex_1()
                    .min_w_0()
                    .child(kicker(label))
                    .child(
                        div()
                            .text_size(px(if password { 16. } else { 13. }))
                            .when(password, |d| d.font_family("Consolas"))
                            .when(label == tr("ui_051_url"), |d| d.text_color(rgb(GREEN)))
                            .child(value),
                    )
                    .when(password, |d| {
                        d.child(
                            div()
                                .h_flex()
                                .gap_2()
                                .items_center()
                                .text_size(px(9.))
                                .text_color(rgb(0x8ba07e))
                                .child(div().h(px(3.)).w(px(30.)).bg(rgb(0x9db68c)).rounded_full())
                                .child(if self.reveal_until.is_some() {
                                    tr("ui_059_hides_automatically_after_15_seconds")
                                } else {
                                    tr("ui_060_password_hidden")
                                }),
                        )
                    }),
            )
            .child(
                div()
                    .h_flex()
                    .gap_1()
                    .when(password, |d| {
                        d.child(
                            Button::new("reveal")
                                .ghost()
                                .small()
                                .icon(IconName::Eye)
                                .tooltip(tr("ui_061_show_hide_password"))
                                .disabled(self.busy)
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.reveal_until = if s.reveal_until.is_some() {
                                        None
                                    } else {
                                        Some(Instant::now() + Duration::from_secs(15))
                                    };
                                    s.last_activity = Instant::now();
                                    cx.notify();
                                })),
                        )
                    })
                    .when(copy, |d| {
                        d.child(
                            Button::new(if password {
                                "copy-password"
                            } else {
                                "copy-user"
                            })
                            .ghost()
                            .small()
                            .icon(IconName::Copy)
                            .tooltip(tr("ui_062_copy"))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |s, _, _, cx| s.copy(password, cx))),
                        )
                    }),
            )
            .into_any_element()
    }
    fn form(&self, cx: &mut Context<Self>) -> AnyElement {
        let edit = self.screen == Screen::Edit;
        let change = self.screen == Screen::Change;
        let import = self.screen == Screen::Import;
        let title = if edit {
            if self.edit_id.is_some() {
                tr("ui_046_edit_password")
            } else {
                tr("ui_063_add_password")
            }
        } else if change {
            tr("ui_064_change_master_password")
        } else {
            tr("ui_065_restore_local_vault")
        };
        let mut form = div()
            .v_flex()
            .gap_5()
            .w_full()
            .max_w(px(700.))
            .child(heading(title, 26.))
            .child(muted(if edit {
                tr("ui_066_keep_important_account_details_in_your_own")
            } else if change {
                tr("ui_067_older_exports_still_require_the_master_pas")
            } else {
                tr("ui_068_enter_the_backup_master_password_replaceme")
            }));
        if edit {
            form = form
                .child(field(
                    tr("ui_069_name"),
                    Input::new(&self.fields.title).disabled(self.busy),
                ))
                .child(field(
                    tr("ui_049_username"),
                    Input::new(&self.fields.user).disabled(self.busy),
                ))
                .child(field(
                    tr("ui_070_password"),
                    Input::new(&self.fields.password)
                        .mask_toggle()
                        .disabled(self.busy),
                ))
                .child(field(
                    tr("ui_071_url_text_only_never_opened_online"),
                    Input::new(&self.fields.url).disabled(self.busy),
                ))
                .child(self.tag_editor(cx))
                .child(field(
                    tr("ui_053_notes"),
                    Textarea::new(&self.fields.notes)
                        .h(px(100.))
                        .disabled(self.busy),
                ));
        } else {
            if change {
                form = form.child(field(
                    tr("ui_003_current_master_password"),
                    Input::new(&self.fields.old).disabled(self.busy),
                ));
            }
            form = form.child(field(
                if change {
                    tr("ui_072_new_master_password_at_least_12_characters")
                } else {
                    tr("ui_073_backup_master_password")
                },
                Input::new(&self.fields.master).disabled(self.busy),
            ));
            if change {
                form = form.child(field(
                    tr("ui_074_confirm_new_master_password"),
                    Input::new(&self.fields.confirm).disabled(self.busy),
                ));
            }
        }
        form = form.child(
            div()
                .h_flex()
                .justify_end()
                .gap_3()
                .pt_3()
                .child(
                    Button::new("form-cancel")
                        .label(tr("ui_017_cancel"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|s, _, w, cx| s.navigate(Nav::Cancel, w, cx))),
                )
                .child(
                    Button::new("form-save")
                        .primary()
                        .label(if edit {
                            tr("ui_075_save_password")
                        } else if import {
                            tr("ui_076_verify_and_continue")
                        } else {
                            tr("ui_077_change_and_lock")
                        })
                        .icon(IconName::Check)
                        .loading(self.busy)
                        .disabled(self.busy)
                        .on_click(cx.listener(|s, _, w, cx| s.submit(w, cx))),
                ),
        );
        div()
            .id("form-scroll")
            .v_flex()
            .items_center()
            .size_full()
            .overflow_y_scroll()
            .p_10()
            .child(form)
            .into_any_element()
    }
    fn tag_editor(&self, cx: &mut Context<Self>) -> AnyElement {
        let selected_lower: Vec<String> = self.edit_tags.iter().map(|t| t.to_lowercase()).collect();
        let suggestions: Vec<String> = self
            .all_tags()
            .into_iter()
            .map(|(tag, _)| tag)
            .filter(|tag| !selected_lower.contains(&tag.to_lowercase()))
            .take(12)
            .collect();
        field(
            tr("ui_tags"),
            div()
                .v_flex()
                .gap_2()
                .when(!self.edit_tags.is_empty(), |d| {
                    d.child(
                        div()
                            .h_flex()
                            .flex_wrap()
                            .gap_2()
                            .children(self.edit_tags.iter().enumerate().map(|(idx, tag)| {
                                let tag_for_remove = tag.clone();
                                div()
                                    .id(SharedString::from(format!("edit-tag-remove-{idx}")))
                                    .h_flex()
                                    .items_center()
                                    .gap_1()
                                    .px_3()
                                    .py_1()
                                    .rounded_full()
                                    .bg(rgb(0xe0ebda))
                                    .text_size(px(11.))
                                    .text_color(rgb(GREEN))
                                    .cursor_pointer()
                                    .hover(|d| d.bg(rgb(0xd4e4cc)))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        if !s.busy {
                                            s.remove_edit_tag(&tag_for_remove, cx);
                                        }
                                    }))
                                    .child(format!("#{tag}"))
                                    .child(div().text_color(rgb(MUTED)).child("×"))
                            })),
                    )
                })
                .child(
                    div()
                        .h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .flex_1()
                                .child(Input::new(&self.fields.tags).disabled(self.busy)),
                        )
                        .child(
                            Button::new("add-tag")
                                .label(tr("ui_add_tag"))
                                .disabled(self.busy)
                                .on_click(cx.listener(|s, _, w, cx| s.commit_tag_input(w, cx))),
                        ),
                )
                .when(!suggestions.is_empty(), |d| {
                    d.child(
                        div()
                            .h_flex()
                            .flex_wrap()
                            .gap_1()
                            .children(suggestions.into_iter().enumerate().map(|(idx, tag)| {
                                let tag_for_add = tag.clone();
                                div()
                                    .id(SharedString::from(format!("edit-tag-suggest-{idx}")))
                                    .px_2()
                                    .py(px(2.))
                                    .rounded_full()
                                    .border_1()
                                    .border_color(rgb(LINE))
                                    .bg(rgb(PAPER))
                                    .text_size(px(10.))
                                    .text_color(rgb(MUTED))
                                    .cursor_pointer()
                                    .hover(|d| d.bg(rgb(SOFT)).text_color(rgb(GREEN)))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        if !s.busy {
                                            s.add_existing_tag(tag_for_add.clone(), cx);
                                        }
                                    }))
                                    .child(format!("+ #{tag}"))
                            })),
                    )
                }),
        )
    }
    fn language_picker(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .v_flex()
            .gap_2()
            .child(muted(tr("ui_language")))
            .child(
                div().h_flex().gap_1().children(
                    [
                        ("system", tr("ui_system_language")),
                        ("en", "English"),
                        ("zh-CN", "简体中文"),
                        ("ja", "日本語"),
                    ]
                    .map(|(code, label)| {
                        Button::new(SharedString::from(format!("language-{code}")))
                            .small()
                            .label(label)
                            .when(language::selection() == code, |button| button.primary())
                            .disabled(self.busy)
                            .on_click(cx.listener(move |s, _, w, cx| match language::set(code) {
                                Ok(()) => {
                                    s.fields.retranslate(!s.exists, w, cx);
                                    w.set_window_title(tr("ui_111_hexa_offline_password_vault"));
                                    Theme::update(cx, |theme| {
                                        theme.font_family = language::font_family().into()
                                    });
                                    s.status = language::error(std::mem::take(&mut s.status));
                                    cx.notify();
                                }
                                Err(error) => s.message(error, true, cx),
                            }))
                    }),
                ),
            )
            .into_any_element()
    }
    fn settings(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("settings-scroll")
            .v_flex()
            .size_full()
            .overflow_y_scroll()
            .px_10()
            .pt_8()
            .pb_8()
            .gap_6()
            .child(kicker(tr("ui_make_it_yours")))
            .child(heading(tr("ui_033_settings"), 28.))
            .child(muted(tr(
                "ui_078_simple_settings_for_your_private_collectio",
            )))
            .child(self.language_picker(cx))
            .child(
                div()
                    .v_flex()
                    .gap_3()
                    .child(kicker(tr("ui_079_security_and_unlocking")))
                    .child(
                        self.setting_row(
                            tr("ui_080_master_password"),
                            tr("ui_081_unlocks_and_encrypts_your_local_vault"),
                            Button::new("change")
                                .ghost()
                                .label(tr("ui_082_change"))
                                .icon(IconName::ChevronRight)
                                .disabled(self.busy)
                                .on_click(cx.listener(|s, _, w, cx| {
                                    s.fields.clear(w, cx);
                                    s.screen = Screen::Change;
                                    s.status.clear();
                                    cx.notify();
                                })),
                        ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .justify_between()
                            .gap_3()
                            .items_center()
                            .rounded_lg()
                            .border_1()
                            .border_color(rgb(LINE))
                            .p_4()
                            .child(
                                div()
                                    .v_flex()
                                    .gap_1()
                                    .child(tr("ui_083_auto_lock"))
                                    .child(muted(tr("ui_084_applies_to_this_session"))),
                            )
                            .child(
                                div().h_flex().gap_1().children(
                                    [
                                        (60, tr("ui_085_1_min")),
                                        (300, tr("ui_086_5_min")),
                                        (900, tr("ui_087_15_min")),
                                    ]
                                    .map(|(v, label)| {
                                        Button::new(SharedString::from(format!("idle-{v}")))
                                            .ghost()
                                            .label(if v == self.idle_seconds {
                                                format!("✓ {label}")
                                            } else {
                                                label.to_string()
                                            })
                                            .small()
                                            .disabled(self.busy)
                                            .on_click(cx.listener(move |s, _, _, cx| {
                                                s.idle_seconds = v;
                                                s.last_activity = Instant::now();
                                                cx.notify();
                                            }))
                                    }),
                                ),
                            ),
                    ),
            )
            .child(
                div()
                    .v_flex()
                    .gap_3()
                    .child(kicker(tr("ui_088_local_backup_and_transfer")))
                    .child(
                        self.setting_row(
                            tr("ui_089_export_encrypted_vault"),
                            tr("ui_090_save_locally_and_import_on_either_platform"),
                            Button::new("export")
                                .ghost()
                                .icon(IconName::Download)
                                .disabled(self.busy)
                                .on_click(cx.listener(|s, _, w, cx| s.export(w, cx))),
                        ),
                    )
                    .child(
                        self.setting_row(
                            tr("ui_065_restore_local_vault"),
                            tr("ui_091_import_a_pvault_file_and_replace_all_local"),
                            Button::new("import")
                                .ghost()
                                .icon(IconName::Upload)
                                .disabled(self.busy)
                                .on_click(cx.listener(|s, _, w, cx| s.import_file(w, cx))),
                        ),
                    ),
            )
            .child(
                div()
                    .v_flex()
                    .rounded_xl()
                    .bg(rgb(SOFT))
                    .p_5()
                    .gap_3()
                    .child(
                        div()
                            .h_flex()
                            .gap_2()
                            .items_center()
                            .text_color(rgb(GREEN))
                            .child(Icon::new(IconName::ShieldCheck).size_4())
                            .child(tr("ui_092_fully_offline_your_passwords_stay_with_you")),
                    )
                    .child(muted(tr(
                        "ui_093_no_cloud_sync_telemetry_or_online_updates",
                    ))),
            )
            .child(muted(concat!("Hexa ", env!("CARGO_PKG_VERSION"))))
            .into_any_element()
    }
    fn setting_row(
        &self,
        title: &'static str,
        subtitle: &'static str,
        button: Button,
    ) -> AnyElement {
        div()
            .h_flex()
            .items_center()
            .justify_between()
            .gap_4()
            .p_4()
            .rounded_lg()
            .border_1()
            .border_color(rgb(LINE))
            .child(div().v_flex().gap_2().child(title).child(muted(subtitle)))
            .child(button)
            .into_any_element()
    }
    fn locked(&self, cx: &mut Context<Self>) -> AnyElement {
        let create = !self.exists;
        let view = cx.entity();
        let language_view = view.clone();
        let label = match language::current() {
            hexa_i18n::Language::Chinese => "中文 ▾",
            hexa_i18n::Language::Japanese => "日本語 ▾",
            _ => "EN ▾",
        };
        let language_menu = popover::Popover::new("locked-language-popover")
            .anchor(Anchor::TopRight)
            .trigger(Button::new("language-menu").ghost().small().label(label)
                .accessibility_label(tr("ui_language")).disabled(self.busy))
            .content(move |_, _, cx| {
                div().v_flex().w(px(180.)).gap_1().children(
                    [("system", tr("ui_system_language")), ("en", "English"), ("zh-CN", "简体中文"), ("ja", "日本語")]
                        .map(|(code, label)| {
                            let view = language_view.clone();
                            Button::new(SharedString::from(format!("language-{code}")))
                                .ghost().label(label).w_full()
                                .when(language::selection() == code, |b| b.primary())
                                .on_click(cx.listener(move |popover, _, w, cx| {
                                    view.update(cx, |s, cx| {
                                        if s.busy { return; }
                                        match language::set(code) {
                                            Ok(()) => {
                                                s.fields.retranslate(!s.exists, w, cx);
                                                w.set_window_title(tr("ui_111_hexa_offline_password_vault"));
                                                Theme::update(cx, |t| t.font_family = language::font_family().into());
                                                s.status = language::error(std::mem::take(&mut s.status));
                                                cx.notify();
                                            }
                                            Err(error) => s.message(error, true, cx),
                                        }
                                    });
                                    popover.dismiss(w, cx);
                                }))
                        })
                )
            });
        let more_menu = popover::Popover::new("locked-more-popover")
            .anchor(Anchor::TopRight)
            .trigger(Button::new("locked-more").ghost().small().label("···")
                .accessibility_label(tr("ui_more")).disabled(self.busy))
            .content(move |_, _, cx| {
                let import_view = view.clone();
                let about_view = view.clone();
                div().v_flex().w(px(220.)).gap_1()
                    .child(Button::new("restore-locked").ghost().label(tr("ui_restore_backup")).w_full()
                        .on_click(cx.listener(move |popover, _, w, cx| {
                            popover.dismiss(w, cx);
                            import_view.update(cx, |s, cx| { if !s.busy { s.import_file(w, cx); } });
                        })))
                    .child(Button::new("about-locked").ghost().label(tr("ui_about_hexa")).w_full()
                        .on_click(cx.listener(move |popover, _, w, cx| {
                            popover.dismiss(w, cx);
                            about_view.update(cx, |s, cx| {
                                if s.busy { return; }
                                w.open_dialog(cx, |d, _, _| d.title("Hexa").centered().w(px(360.))
                                    .child(div().v_flex().gap_3().child(tr("ui_slogan"))
                                        .child(muted(tr("ui_092_fully_offline_your_passwords_stay_with_you")))
                                        .child(muted(concat!("Hexa ", env!("CARGO_PKG_VERSION"))))));
                            });
                        })))
            });
        div().v_flex().size_full().bg(rgb(PAPER))
            .child(div().h_flex().w_full().justify_end().items_center().gap_2().px_6().py_4()
                .child(language_menu).child(more_menu))
            .child(div().id("unlock-scroll").v_flex().flex_1().min_h_0().w_full()
                .overflow_y_scroll().px_8().pb_10()
                .child(div().v_flex().w_full().min_h_full().items_center().justify_center().py_6()
                    .child(div().v_flex().w_full().max_w(px(320.)).items_center()
                        .child(div().size(px(44.)).rounded_xl().bg(rgb(GREEN)).flex().items_center().justify_center()
                            .child(Icon::new(IconName::ShieldCheck).size_6().text_color(rgb(0xf4f8ed))))
                        .child(div().mt_4().child(heading("Hexa", 29.)))
                        .child(div().mt_2().mb_7().text_size(px(12.)).text_color(rgb(MUTED)).child(tr("ui_slogan")))
                        .child(div().v_flex().w_full().gap_3()
                            .child(Input::new(&self.fields.master).large().mask_toggle()
                                .aria_label(tr("ui_080_master_password")).disabled(self.busy))
                            .when(create, |d| d.child(Input::new(&self.fields.confirm).large().mask_toggle()
                                .aria_label(tr("ui_102_confirm_master_password")).disabled(self.busy)))
                            .when(!self.status.is_empty(), |d| d.child(div().id("unlock-message").text_size(px(12.))
                                .line_height(px(20.)).text_color(rgb(if self.error { 0xa65843 } else { GREEN })).child(self.status.clone())))
                            .child(Button::new("unlock").primary().large().h(px(44.)).w_full()
                                .label(if create { tr("ui_103_create_vault") } else { tr("ui_unlock") })
                                .loading(self.busy).disabled(self.busy)
                                .on_click(cx.listener(|s, _, w, cx| s.submit(w, cx)))))
                        .when(create, |d| d.child(div().mt_4().text_size(px(11.)).text_color(rgb(MUTED))
                            .child(tr("ui_master_unrecoverable")))))))
            .into_any_element()
    }

}
impl Render for Ui {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if platform::take_system_lock() {
            self.lock(w, cx);
        }
        let content = if self.screen == Screen::Locked {
            self.locked(cx)
        } else if self.screen == Screen::Import && self.rows.is_empty() {
            self.form(cx)
        } else {
            div()
                .h_flex()
                .items_stretch()
                .flex_1()
                .h_full()
                .min_h_0()
                .w_full()
                .child(self.sidebar(cx))
                .child(if self.screen == Screen::Main {
                    self.list(cx)
                } else {
                    div().into_any_element()
                })
                .child(
                    div()
                        .v_flex()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .child(match self.screen {
                            Screen::Main => self.detail(cx),
                            Screen::Settings => self.settings(cx),
                            _ => self.form(cx),
                        }),
                )
                .into_any_element()
        };
        div()
            .id("hexa")
            .track_focus(&self.focus)
            .v_flex()
            .size_full()
            .overflow_hidden()
            .bg(rgb(0xffffff))
            .text_color(rgb(INK))
            .font_family(language::font_family())
            .text_size(px(14.))
            .capture_any_mouse_down(cx.listener(|s, _, _, _| s.last_activity = Instant::now()))
            .capture_key_down(cx.listener(|s, _, _, _| s.last_activity = Instant::now()))
            .capture_action(cx.listener(|s, _: &input::Copy, w, cx| {
                if s.copy_input_selection(w, cx).0 {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|s, _: &input::Cut, w, cx| {
                let (handled, copied) = s.copy_input_selection(w, cx);
                if handled {
                    cx.stop_propagation();
                    if copied {
                        w.dispatch_action(Box::new(input::Backspace), cx);
                    }
                }
            }))
            .on_action(cx.listener(|s, _: &LockNow, w, cx| s.lock(w, cx)))
            .on_action(cx.listener(|s, _: &NewEntry, w, cx| {
                if s.screen != Screen::Locked {
                    s.navigate(Nav::New, w, cx)
                }
            }))
            .on_action(cx.listener(|s, _: &SaveEntry, w, cx| {
                if s.screen == Screen::Edit {
                    s.submit(w, cx)
                }
            }))
            .on_action(cx.listener(|s, _: &QuitApp, w, cx| s.navigate(Nav::Quit, w, cx)))
            .on_action(cx.listener(|s, _: &CancelForm, w, cx| {
                if !matches!(s.screen, Screen::Locked | Screen::Main) {
                    s.navigate(Nav::Cancel, w, cx)
                }
            }))
            .child(
                div()
                    .h_flex()
                    .items_stretch()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(content),
            )
            .when(self.screen != Screen::Locked && !self.status.is_empty(), |d| {
                d.child(
                    div()
                        .h_flex()
                        .items_center()
                        .gap_2()
                        .px_6()
                        .py_3()
                        .border_t_1()
                        .border_color(rgb(LINE))
                        .bg(rgb(if self.error { 0xfff4ef } else { PAPER }))
                        .text_color(rgb(if self.error { 0xa65843 } else { GREEN }))
                        .text_size(px(12.))
                        .child(
                            Icon::new(if self.error {
                                IconName::CircleAlert
                            } else {
                                IconName::ShieldCheck
                            })
                            .size_4(),
                        )
                        .child(self.status.clone()),
                )
            })
    }
}
fn muted(text: impl Into<SharedString>) -> AnyElement {
    div()
        .text_size(px(12.))
        .text_color(rgb(MUTED))
        .line_height(px(22.))
        .child(text.into())
        .into_any_element()
}
fn kicker(text: impl Into<SharedString>) -> AnyElement {
    div()
        .text_size(px(10.))
        .text_color(rgb(MUTED))
        .child(text.into())
        .into_any_element()
}
fn heading(text: impl Into<SharedString>, size: f32) -> AnyElement {
    div()
        .text_size(px(size))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
        .into_any_element()
}
fn field(label: &'static str, input: impl IntoElement) -> AnyElement {
    div()
        .v_flex()
        .gap_2()
        .w_full()
        .child(
            div()
                .text_size(px(12.))
                .text_color(rgb(0x75846d))
                .child(label),
        )
        .child(input)
        .into_any_element()
}
fn pill(text: &'static str) -> AnyElement {
    div()
        .px_2()
        .py_1()
        .rounded_full()
        .bg(rgb(0xf0f5e9))
        .text_color(rgb(0x809271))
        .text_size(px(10.))
        .child(text)
        .into_any_element()
}
fn logo() -> AnyElement {
    div()
        .h_flex()
        .gap_3()
        .items_center()
        .child(
            div()
                .w(px(36.))
                .h(px(41.))
                .rounded_xl()
                .bg(rgb(GREEN))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    Icon::new(IconName::ShieldCheck)
                        .size_5()
                        .text_color(rgb(0xf4f8ed)),
                ),
        )
        .child(
            div()
                .v_flex()
                .gap_1()
                .child(
                    div()
                        .text_size(px(22.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Hexa"),
                )
                .child(
                    div()
                        .text_size(px(9.))
                        .text_color(rgb(MUTED))
                        .child(tr("ui_107_offline_vault")),
                ),
        )
        .into_any_element()
}
fn avatar(title: &str, size: f32) -> AnyElement {
    let c = title.chars().next().unwrap_or('密');
    div()
        .size(px(size))
        .flex_shrink_0()
        .rounded_lg()
        .bg(rgb(if c.is_ascii() { 0xecf1e4 } else { 0xe6eee1 }))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(size * 0.43))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(if c.is_ascii() { 0x6c845a } else { GREEN }))
        .child(c.to_uppercase().to_string())
        .into_any_element()
}
fn main() {
    if let Err(e) = start() {
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::*;
            let title: Vec<u16> = "Hexa".encode_utf16().chain(Some(0)).collect();
            let text: Vec<u16> = e.to_string().encode_utf16().chain(Some(0)).collect();
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}
fn start() -> anyhow::Result<()> {
    let home = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| anyhow::anyhow!(tr("ui_108_cannot_locate_the_local_app_data_directory")))?;
    let mut dir = home.join("Hexa");
    #[cfg(feature = "ui-review")]
    let mut review_dir = None;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--data-dir" {
            dir = args
                .next()
                .ok_or_else(|| anyhow::anyhow!(tr("ui_109_local_data_directory_is_missing")))?
                .into();
        }
        #[cfg(feature = "ui-review")]
        if arg == "--review-dir" {
            let p: PathBuf = args
                .next()
                .ok_or_else(|| anyhow::anyhow!(tr("ui_110_review_output_directory_is_missing")))?
                .into();
            vault_core::require_local(&p)?;
            std::fs::create_dir_all(&p)?;
            dir = p.join(format!("synthetic-{}", std::process::id()));
            review_dir = Some(p);
        }
    }
    let engine = Arc::new(Mutex::new(Vault::open(dir.join("personal.pvault"))?));
    language::init(&dir);
    #[cfg(feature = "ui-review")]
    let pref_dir = if review_dir.is_some() {
        None
    } else {
        Some(dir.clone())
    };
    #[cfg(not(feature = "ui-review"))]
    let pref_dir = Some(dir.clone());
    #[cfg(feature = "ui-review")]
    if review_dir.is_some() {
        if let Ok(code) = std::env::var("HEXA_REVIEW_LANGUAGE") {
            language::set(&code).map_err(anyhow::Error::msg)?;
        }
    }
    platform::watch(&engine);
    gpui_kit::application()
        .with_assets(AppAssets)
        .with_http_client(Arc::new(Offline))
        .run(move |cx| {
            gpui_kit::init(cx);
            Theme::change(ThemeMode::Light, None, cx);
            Theme::update(cx, |t| {
                t.font_family = language::font_family().into();
                t.font_size = px(14.);
                t.radius = px(8.);
                t.radius_lg = px(14.);
                t.primary = rgb(GREEN).into();
                t.primary_hover = rgb(0x1f5541).into();
                t.primary_active = rgb(0x194632).into();
                t.primary_foreground = rgb(0xffffff).into();
                t.button_primary = rgb(GREEN).into();
                t.button_primary_hover = rgb(0x1f5541).into();
                t.button_primary_active = rgb(0x194632).into();
                t.button_primary_foreground = rgb(0xffffff).into();
                t.background = rgb(0xffffff).into();
                t.foreground = rgb(INK).into();
                t.border = rgb(LINE).into();
                t.input = rgb(LINE).into();
                t.ring = rgb(0x84a976).into();
            });
            cx.bind_keys([
                KeyBinding::new("ctrl-l", LockNow, None),
                KeyBinding::new("ctrl-n", NewEntry, None),
                KeyBinding::new("ctrl-s", SaveEntry, None),
                KeyBinding::new("ctrl-q", QuitApp, None),
                KeyBinding::new("escape", CancelForm, None),
            ]);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            let saved_size = pref_dir.as_deref().and_then(load_window_size);
            let bounds = match cx.primary_display() {
                Some(display) => initial_window_bounds(display.visible_bounds(), saved_size),
                None => Bounds::new(
                    point(px(WINDOW_MARGIN_X * 0.5), px(WINDOW_MARGIN_TOP)),
                    saved_size.unwrap_or_else(|| {
                        size(px(DEFAULT_WINDOW_WIDTH), px(DEFAULT_WINDOW_HEIGHT))
                    }),
                ),
            };
            let min_size = size(
                px(MIN_WINDOW_WIDTH).min(bounds.size.width),
                px(MIN_WINDOW_HEIGHT).min(bounds.size.height),
            );
            let window_pref_dir = pref_dir.clone();
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(min_size),
                    titlebar: Some(TitlebarOptions {
                        title: Some(tr("ui_111_hexa_offline_password_vault").into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                cx,
                move |w, cx| {
                    cx.new(|cx| {
                        let mut ui = Ui::new(engine, w, cx);
                        ui.window_pref_dir = window_pref_dir;
                        #[cfg(feature = "ui-review")]
                        if let Some(p) = review_dir {
                            ui.prepare_review(p, w, cx);
                        }
                        ui
                    })
                },
            )
            .detach_and_log_err(cx);
        });
    Ok(())
}

fn initial_window_bounds(
    visible: Bounds<Pixels>,
    saved: Option<gpui_kit::gpui::Size<Pixels>>,
) -> Bounds<Pixels> {
    let preferred =
        saved.unwrap_or_else(|| size(px(DEFAULT_WINDOW_WIDTH), px(DEFAULT_WINDOW_HEIGHT)));
    let vis_w = f32::from(visible.size.width);
    let vis_h = f32::from(visible.size.height);
    let max_w = (vis_w - WINDOW_MARGIN_X).max(400.);
    let max_h = (vis_h - WINDOW_MARGIN_TOP - WINDOW_MARGIN_BOTTOM).max(320.);
    let width = f32::from(preferred.width)
        .min(max_w)
        .max(MIN_WINDOW_WIDTH.min(max_w));
    let height = f32::from(preferred.height)
        .min(max_h)
        .max(MIN_WINDOW_HEIGHT.min(max_h));
    let origin_x = f32::from(visible.origin.x) + ((vis_w - width) * 0.5).max(WINDOW_MARGIN_X * 0.5);
    let usable_top = f32::from(visible.origin.y) + WINDOW_MARGIN_TOP;
    let usable_h = (vis_h - WINDOW_MARGIN_TOP - WINDOW_MARGIN_BOTTOM).max(0.);
    let origin_y = usable_top + ((usable_h - height) * 0.5).max(0.);
    Bounds::new(point(px(origin_x), px(origin_y)), size(px(width), px(height)))
}

fn load_window_size(dir: &std::path::Path) -> Option<gpui_kit::gpui::Size<Pixels>> {
    let text = std::fs::read_to_string(dir.join(WINDOW_PREF_FILE)).ok()?;
    let (w, h) = text.trim().split_once('x')?;
    let w: f32 = w.parse().ok()?;
    let h: f32 = h.parse().ok()?;
    if w.is_finite() && h.is_finite() && w >= 400. && h >= 320. && w <= 7680. && h <= 4320. {
        Some(size(px(w), px(h)))
    } else {
        None
    }
}

fn save_window_size(dir: &std::path::Path, current: gpui_kit::gpui::Size<Pixels>) {
    let w = f32::from(current.width).round();
    let h = f32::from(current.height).round();
    if w >= 400. && h >= 320. && w <= 7680. && h <= 4320. {
        let _ = std::fs::write(dir.join(WINDOW_PREF_FILE), format!("{w:.0}x{h:.0}"));
    }
}
#[cfg(feature = "ui-review")]
impl Ui {
    fn prepare_review(&mut self, path: PathBuf, w: &mut Window, cx: &mut Context<Self>) {
        let mut v = self.engine.lock().unwrap();
        v.create("synthetic review master 123456").unwrap();
        for (title, user, url, notes, favorite) in [
            (
                "家里的 Wi-Fi",
                "Home_5G",
                "",
                "路由器在客厅电视柜旁。",
                false,
            ),
            (
                "阿里云",
                "lin_cloud",
                "https://aliyun.com",
                "个人云服务器控制台。",
                false,
            ),
            (
                "Notion",
                "lin.work@example.invalid",
                "https://notion.so",
                "工作与个人知识整理。",
                true,
            ),
            ("微信", "lin_daily", "", "日常通讯账号。", false),
            (
                "Google",
                "lin.personal@example.invalid",
                "https://accounts.google.com",
                "个人邮箱与日常使用账号。",
                true,
            ),
            (
                "GitHub",
                "lin.dev@example.invalid",
                "https://github.com",
                "个人开发账号。\n恢复代码请单独妥善保管。",
                true,
            ),
        ] {
            let mut e = Entry::new(
                title.into(),
                user.into(),
                "synthetic record password".into(),
                url.into(),
                notes.into(),
            )
            .unwrap();
            e.favorite = favorite;
            v.put(e).unwrap();
        }
        drop(v);
        self.screen = Screen::Main;
        self.refresh();
        self.review = Some((path, 0, Instant::now() + Duration::from_secs(3)));
        self.status.clear();
        self.fields.clear(w, cx);
        cx.notify();
    }
    fn review_step(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some((path, step, when)) = &self.review else {
            return;
        };
        if Instant::now() < *when {
            return;
        }
        let path = path.clone();
        let step = *step;
        let filename = [
            "gpui-main.png",
            "gpui-edit.png",
            "gpui-settings.png",
            "gpui-locked.png",
        ][step];
        // Hidden windows may not receive OS paint events. Render a fresh scene
        // outside the entity borrow before capturing it, then advance the UI.
        self.review = None;
        let view = cx.entity();
        w.defer(cx, move |w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
            if let Err(e) = w
                .render_to_image()
                .and_then(|i| i.save(path.join(filename)).map_err(Into::into))
            {
                let _ = std::fs::write(path.join("review-error.txt"), e.to_string());
                cx.quit();
                return;
            }
            view.update(cx, |ui, cx| {
                match step {
                    0 => ui.go(Nav::New, w, cx),
                    1 => ui.go(Nav::Settings, w, cx),
                    2 => ui.lock(w, cx),
                    _ => {
                        cx.quit();
                        return;
                    }
                }
                ui.review = Some((path, step + 1, Instant::now() + Duration::from_secs(2)));
                cx.notify();
            });
        });
    }
}
#[cfg(test)]
mod tests {
    use super::Offline;
    #[test]
    fn offline_transport_never_sends() {
        use http_client::HttpClient;
        let request = http_client::Request::builder()
            .uri("https://example.invalid")
            .body(http_client::AsyncBody::empty())
            .unwrap();
        assert!(smol::block_on(Offline.send(request)).is_err());
    }
}

#[cfg(all(test, feature = "ui-review"))]
mod ui_tests {
    use super::{
        initial_window_bounds, load_window_size, save_window_size, Entry, Nav, Screen, SortOrder,
        Ui, Vault, DEFAULT_WINDOW_HEIGHT, DEFAULT_WINDOW_WIDTH, WINDOW_MARGIN_BOTTOM,
        WINDOW_MARGIN_TOP, WINDOW_MARGIN_X,
    };
    use gpui_kit::component::Root;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{point, px, size, AppContext, Bounds, TestAppContext};
    use std::sync::{Arc, Mutex};

    #[gpui_kit::test]
    fn file_prompts_cancel_export_import_and_lock_safely(cx: &mut TestAppContext) {
        let directory = tempfile::tempdir().unwrap();
        let vault_path = directory.path().join("dialog-test.pvault");
        let mut vault = Vault::open(vault_path.clone()).unwrap();
        vault.create("synthetic dialog master 123456").unwrap();
        let encrypted = vault.export_bytes().unwrap();
        let engine = Arc::new(Mutex::new(vault));
        cx.update(gpui_kit::init);
        let mut view = None;
        let (_, cx) = cx.add_window_view(|window, cx| {
            let ui = cx.new(|cx| Ui::new(engine.clone(), window, cx));
            view = Some(ui.clone());
            Root::new(ui, window, cx)
        });
        let view = view.unwrap();
        cx.update(|window, cx| view.update(cx, |ui, cx| {
            ui.screen = Screen::Main;
            ui.export(window, cx);
            ui.export(window, cx); // Repeated clicks must not queue more dialogs.
        }));
        assert!(cx.did_prompt_for_new_path());
        cx.simulate_new_path_selection(|_| None);
        cx.run_until_parked();
        assert!(!cx.did_prompt_for_new_path());
        view.read_with(cx, |ui, _| {
            assert!(ui.file_picker.is_none());
            assert!(!ui.busy && !ui.error);
        });
        let exported = directory.path().join("exported.pvault");
        cx.update(|window, cx| view.update(cx, |ui, cx| ui.export(window, cx)));
        cx.simulate_new_path_selection(|_| Some(exported.clone()));
        cx.run_until_parked();
        assert_eq!(std::fs::read(&exported).unwrap(), encrypted);
        cx.update(|window, cx| view.update(cx, |ui, cx| {
            ui.import_file(window, cx);
            ui.import_file(window, cx);
        }));
        assert!(cx.did_prompt_for_paths());
        cx.simulate_path_prompt_response(|options| {
            assert!(options.files && !options.directories && !options.multiple);
            None
        });
        cx.run_until_parked();
        assert!(!cx.did_prompt_for_paths());
        view.read_with(cx, |ui, _| assert!(ui.screen == Screen::Main && ui.import.is_none()));
        cx.update(|window, cx| view.update(cx, |ui, cx| ui.import_file(window, cx)));
        cx.simulate_path_prompt_response(|_| Some(vec![directory.path().join("absent.pvault")]));
        cx.run_until_parked();
        view.read_with(cx, |ui, _| assert!(ui.error && ui.file_picker.is_none()));
        cx.update(|window, cx| view.update(cx, |ui, cx| ui.import_file(window, cx)));
        cx.simulate_path_prompt_response(|_| Some(vec![exported.clone()]));
        cx.run_until_parked();
        view.read_with(cx, |ui, _| {
            assert!(ui.screen == Screen::Import);
            assert_eq!(ui.import.as_ref().unwrap(), &encrypted);
        });
        // Locking while the picker is pending must ignore its late selection.
        cx.update(|window, cx| view.update(cx, |ui, cx| {
            ui.import_file(window, cx);
            ui.lock(window, cx);
        }));
        cx.simulate_path_prompt_response(|_| Some(vec![exported.clone()]));
        cx.run_until_parked();
        view.read_with(cx, |ui, _| {
            assert!(ui.screen == Screen::Locked);
            assert!(ui.file_picker.is_none() && ui.import.is_none());
            assert!(!ui.engine.lock().unwrap().is_unlocked());
        });
        assert_eq!(std::fs::read(&vault_path).unwrap(), encrypted);
    }

    #[gpui_kit::test]
    fn real_components_unlock_save_edit_and_lock(cx: &mut TestAppContext) {
        let directory = tempfile::tempdir().unwrap();
        let mut vault = Vault::open(directory.path().join("ui-test.pvault")).unwrap();
        let password = "synthetic UI master 123456";
        vault.create(password).unwrap();
        vault
            .put(
                Entry::new(
                    "已有记录".into(),
                    "test@example.invalid".into(),
                    "synthetic record password".into(),
                    "".into(),
                    "".into(),
                )
                .unwrap(),
            )
            .unwrap();
        vault.lock();
        let engine = Arc::new(Mutex::new(vault));
        super::language::init(directory.path());
        cx.update(gpui_kit::init);
        let mut view = None;
        let (_, cx) = cx.add_window_view(|window, cx| {
            let ui = cx.new(|cx| Ui::new(engine.clone(), window, cx));
            view = Some(ui.clone());
            Root::new(ui, window, cx)
        });
        let view = view.unwrap();
        cx.update(|window, cx| {
            view.update(cx, |ui, cx| {
                Ui::set(
                    &ui.fields.master,
                    "kept while changing language",
                    window,
                    cx,
                )
            });
            window.render_frame(cx);
            window.click("language-menu", cx);
            window.render_frame(cx);
            window.click("language-ja", cx);
        });
        view.read_with(cx, |ui, cx| {
            assert_eq!(super::language::tr("ui_033_settings"), "設定");
            assert_eq!(
                ui.fields.master.read(cx).value().as_str(),
                "kept while changing language"
            );
            assert!(!ui.engine.lock().unwrap().is_unlocked());
        });
        super::language::init(directory.path());
        assert_eq!(super::language::selection(), "ja");
        cx.update(|window, cx| {
            window.render_frame(cx);
            window.click("language-menu", cx);
            window.render_frame(cx);
            window.click("language-en", cx);
        });
        cx.update(|window, cx| {
            view.update(cx, |ui, cx| {
                Ui::set(&ui.fields.master, "incorrect", window, cx)
            });
            window.render_frame(cx);
            window.click("unlock", cx);
        });
        cx.run_until_parked();
        view.read_with(cx, |ui, _| {
            assert!(ui.screen == Screen::Locked);
            assert!(ui.error);
        });
        cx.update(|window, cx| {
            view.update(cx, |ui, cx| {
                Ui::set(&ui.fields.master, password, window, cx)
            });
            window.render_frame(cx);
            window.click("unlock", cx);
        });
        cx.run_until_parked();
        view.read_with(cx, |ui, _| {
            assert!(ui.screen == Screen::Main);
            assert_eq!(ui.rows.len(), 1);
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            window.click("add", cx);
            view.update(cx, |ui, cx| {
                Ui::set(&ui.fields.title, "新记录🔑", window, cx);
                Ui::set(&ui.fields.user, "local@example.invalid", window, cx);
                Ui::set(&ui.fields.password, " 保留空格 password ", window, cx);
            });
            window.render_frame(cx);
            window.click("form-save", cx);
        });
        cx.run_until_parked();
        view.read_with(cx, |ui, _| {
            assert!(ui.screen == Screen::Main);
            assert_eq!(ui.rows.len(), 2);
            assert_eq!(ui.selected.as_ref().unwrap().title, "新记录🔑");
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            window.click("star", cx);
        });
        cx.run_until_parked();
        view.read_with(cx, |ui, _| assert!(ui.selected.as_ref().unwrap().favorite));
        cx.update(|window, cx| {
            window.render_frame(cx);
            window.click("edit", cx);
            view.update(cx, |ui, cx| Ui::set(&ui.fields.title, "已编辑", window, cx));
            window.render_frame(cx);
            window.click("form-save", cx);
        });
        cx.run_until_parked();
        view.read_with(cx, |ui, _| {
            assert!(ui.selected.as_ref().unwrap().favorite);
            assert_eq!(ui.selected.as_ref().unwrap().title, "已编辑");
        });
        cx.update(|window, cx| {
            view.update(cx, |ui, cx| {
                ui.go(Nav::New, window, cx);
                Ui::set(&ui.fields.password, "must not survive lock", window, cx);
                ui.lock(window, cx);
            });
        });
        view.read_with(cx, |ui, cx| {
            assert!(ui.screen == Screen::Locked);
            assert!(ui.rows.is_empty());
            assert!(ui.selected.is_none());
            assert!(ui.fields.password.read(cx).value().is_empty());
            assert!(!ui.engine.lock().unwrap().is_unlocked());
        });
    }

    #[test]
    fn window_bounds_keep_titlebar_visible_on_scaled_displays() {
        // 1920x1080 at 150% DPI leaves roughly 1280x688 logical work area.
        let small = Bounds::new(point(px(0.), px(0.)), size(px(1280.), px(688.)));
        let b = initial_window_bounds(small, None);
        assert!(f32::from(b.origin.y) >= WINDOW_MARGIN_TOP);
        assert!(f32::from(b.origin.y + b.size.height) <= 688. - WINDOW_MARGIN_BOTTOM + 1.);
        assert!(f32::from(b.size.width) <= 1280. - WINDOW_MARGIN_X + 1.);

        // Saved oversized window size is clamped to the current display.
        let clamped = initial_window_bounds(small, Some(size(px(2400.), px(1500.))));
        assert!(f32::from(clamped.origin.y) >= WINDOW_MARGIN_TOP);
        assert!(f32::from(clamped.size.height) <= 688. - WINDOW_MARGIN_TOP - WINDOW_MARGIN_BOTTOM + 1.);

        // Large display uses preferred default size and centers cleanly.
        let large = Bounds::new(point(px(0.), px(0.)), size(px(1920.), px(1040.)));
        let centered = initial_window_bounds(large, None);
        assert_eq!(centered.size, size(px(DEFAULT_WINDOW_WIDTH), px(DEFAULT_WINDOW_HEIGHT)));
        assert!(f32::from(centered.origin.y) > WINDOW_MARGIN_TOP);

        // Window size persistence roundtrip.
        let dir = tempfile::tempdir().unwrap();
        save_window_size(dir.path(), size(px(1024.), px(640.)));
        assert_eq!(load_window_size(dir.path()), Some(size(px(1024.), px(640.))));
    }

    #[gpui_kit::test]
    fn tags_sorting_and_notes_search_work_in_ui(cx: &mut TestAppContext) {
        let directory = tempfile::tempdir().unwrap();
        let mut vault = Vault::open(directory.path().join("tags-ui.pvault")).unwrap();
        let password = "synthetic UI master 123456";
        vault.create(password).unwrap();
        let mut first = Entry::new(
            "Zeta".into(),
            "zeta@example.invalid".into(),
            "pass-z".into(),
            "".into(),
            "special keyword note".into(),
        )
        .unwrap();
        first.tags = vec!["风鸟".into(), "测试".into()];
        vault.put(first).unwrap();
        let mut second = Entry::new(
            "Alpha".into(),
            "alpha@example.invalid".into(),
            "pass-a".into(),
            "".into(),
            "".into(),
        )
        .unwrap();
        second.tags = vec!["个人".into()];
        vault.put(second).unwrap();
        vault.lock();
        let engine = Arc::new(Mutex::new(vault));
        cx.update(gpui_kit::init);
        let mut view = None;
        let (_, cx) = cx.add_window_view(|window, cx| {
            let ui = cx.new(|cx| Ui::new(engine.clone(), window, cx));
            view = Some(ui.clone());
            Root::new(ui, window, cx)
        });
        let view = view.unwrap();
        cx.update(|window, cx| {
            view.update(cx, |ui, cx| Ui::set(&ui.fields.master, password, window, cx));
            window.render_frame(cx);
            window.click("unlock", cx);
        });
        cx.run_until_parked();
        view.read_with(cx, |ui, _| {
            assert_eq!(ui.rows.len(), 2);
            assert_eq!(ui.all_tags().len(), 3);
            assert!(ui.sort == SortOrder::Added);
        });
        // Add a new record with comma-separated tags and verify persistence.
        cx.update(|window, cx| {
            window.render_frame(cx);
            window.click("add", cx);
            view.update(cx, |ui, cx| {
                Ui::set(&ui.fields.title, "Beta", window, cx);
                Ui::set(&ui.fields.password, "pass-b", window, cx);
                Ui::set(&ui.fields.tags, "风鸟，API", window, cx);
            });
            window.render_frame(cx);
            window.click("form-save", cx);
        });
        cx.run_until_parked();
        view.read_with(cx, |ui, _| {
            assert_eq!(ui.selected.as_ref().unwrap().tags, vec!["风鸟", "API"]);
        });
        // Cycle sort order and filter by sidebar tag.
        cx.update(|window, cx| {
            window.render_frame(cx);
            window.click("sort-toggle", cx);
            window.render_frame(cx);
            window.click("sort-toggle", cx);
            window.render_frame(cx);
            window.click("sidebar-tag-0", cx);
        });
        view.read_with(cx, |ui, _| {
            assert!(ui.sort == SortOrder::Name);
            assert_eq!(ui.selected_tag.as_deref(), Some("风鸟"));
        });
    }
}

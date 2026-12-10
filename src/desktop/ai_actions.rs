//! AI assistant multi-channel settings actions for [`Workbench`]: per-channel OS Keyring
//! API key sync, channel CRUD, protocol & base URL editing, per-channel `/models` fetching
//! and user-curated model checklists, cross-channel primary/fast model bindings, and
//! cancellable live connectivity probing.

use super::{workbench::Workbench, writer::Writer};
use crate::{
    ai::{AbortHandle, AiError, AiManager, AiProtocol, ChatMessage, StreamEvent},
    preferences::AiProviderPresetId,
    secrets::{OverlaySecretStore, SecretStore, ai_api_key_secret_name},
};
use gpui_kit::*;
use std::sync::{Arc, mpsc};

/// Payload for dispatching an in-editor Inline AI rewrite or Ghost Ink stream.
pub(super) struct WriterAiJob {
    pub writer: Entity<Writer>,
    pub generation: u64,
    pub extra_system: String,
    pub messages: Vec<ChatMessage>,
    pub temperature_cap: Option<f32>,
    pub abort: AbortHandle,
    pub ghost_mode: bool,
}

impl Workbench {
    /// Load the expanded AI channel's API key from the OS Keyring on a background worker.
    /// Uses a monotonic generation guard so rapid accordion switching never writes a stale key.
    pub(super) fn load_ai_api_key_for_channel(
        &mut self,
        channel_id: &str,
        w: &mut Window,
        c: &mut Context<Self>,
    ) {
        self.ai_key_generation = self.ai_key_generation.wrapping_add(1);
        let generation = self.ai_key_generation;
        let ch_id = channel_id.to_owned();
        let secret_name = ai_api_key_secret_name(&ch_id);

        if self.ephemeral {
            let val = self
                .secrets
                .get(&secret_name)
                .ok()
                .flatten()
                .unwrap_or_default();
            self.ai_channel_keys_saved
                .insert(ch_id, !val.trim().is_empty());
            self.ai_api_key.update(c, |input, c| {
                input.set_value(val, w, c);
            });
            return;
        }

        let secrets = self.secrets.clone();
        let worker = c
            .background_executor()
            .spawn(async move { secrets.get(&secret_name) });
        c.spawn_in(w, async move |this, c| {
            let result = worker.await;
            let _ = this.update_in(c, |s, w, c| {
                if s.ai_key_generation != generation {
                    return;
                }
                let val = result.ok().flatten().unwrap_or_default();
                s.ai_channel_keys_saved
                    .insert(ch_id, !val.trim().is_empty());
                s.ai_api_key.update(c, |input, c| {
                    input.set_value(val, w, c);
                });
                c.notify();
            });
        })
        .detach();
    }

    /// Asynchronously check which configured channels have a saved API key in OS Keyring
    /// so collapsed channel cards can display accurate key badges without blocking the UI thread.
    pub(super) fn refresh_all_ai_channel_key_status(&mut self, c: &mut Context<Self>) {
        let ids: Vec<String> = self
            .prefs
            .ai
            .channels
            .iter()
            .map(|ch| ch.id.clone())
            .collect();
        if self.ephemeral {
            self.ai_channel_keys_saved.clear();
            for id in ids {
                let has = self.secrets.has(&ai_api_key_secret_name(&id));
                self.ai_channel_keys_saved.insert(id, has);
            }
            return;
        }
        let secrets = self.secrets.clone();
        let worker = c.background_executor().spawn(async move {
            ids.into_iter()
                .map(|id| {
                    let has = secrets.has(&ai_api_key_secret_name(&id));
                    (id, has)
                })
                .collect::<Vec<_>>()
        });
        c.spawn(async move |this, c| {
            let statuses = worker.await;
            let _ = this.update(c, |s, c| {
                for (id, has) in statuses {
                    s.ai_channel_keys_saved.insert(id, has);
                }
                c.notify();
            });
        })
        .detach();
    }

    /// Persist the current AI API key input for the expanded channel into the OS Keyring.
    /// Never writes credentials into `appearance.conf`.
    pub(super) fn persist_ai_api_key(&mut self, c: &mut Context<Self>) {
        let Some(ch_id) = self.ai_expanded_channel.clone() else {
            return;
        };
        if self.prefs.ai.channel(&ch_id).is_none() {
            return;
        }
        let secret_name = ai_api_key_secret_name(&ch_id);
        let val = self.ai_api_key.read(c).value().trim().to_owned();
        self.ai_channel_keys_saved.insert(ch_id, !val.is_empty());

        if self.ephemeral {
            if val.is_empty() {
                let _ = self.secrets.delete(&secret_name);
            } else {
                let _ = self.secrets.set(&secret_name, &val);
            }
            c.notify();
            return;
        }

        let secrets = self.secrets.clone();
        let worker = c.background_executor().spawn(async move {
            if val.is_empty() {
                secrets.delete(&secret_name)
            } else {
                secrets.set(&secret_name, &val)
            }
        });
        c.spawn(async move |this, c| {
            let res = worker.await;
            let _ = this.update(c, |s, c| {
                if let Err(err) = res {
                    s.notice = Some(
                        crate::i18n::t(s.prefs.language).keychain_write_failed(&err.to_string()),
                    );
                }
                c.notify();
            });
        })
        .detach();
    }

    /// Build a live [`SecretStore`] snapshot overlaying any just-typed API key for the expanded
    /// channel on top of the persistent store so every channel's Keyring entry remains accessible.
    pub(super) fn effective_ai_secret_store(&self, cx: &App) -> Arc<dyn SecretStore> {
        if let Some(ch_id) = self.ai_expanded_channel.as_deref() {
            let typed = self.ai_api_key.read(cx).value().trim().to_owned();
            if !typed.is_empty() {
                return Arc::new(OverlaySecretStore::with_override(
                    self.secrets.clone(),
                    ai_api_key_secret_name(ch_id),
                    typed,
                ));
            }
        }
        self.secrets.clone()
    }

    /// Populate the expanded channel's editor inputs from `self.prefs.ai` and reload its Keyring key.
    fn load_expanded_channel_inputs(&mut self, w: &mut Window, c: &mut Context<Self>) {
        let expanded = self.ai_expanded_channel.clone();
        if let Some(ch_id) = expanded
            && let Some(ch) = self.prefs.ai.channel(&ch_id).cloned()
        {
            let name = ch.display_name().to_owned();
            let url = ch.effective_base_url().to_owned();
            let default_url = ch.preset.default_base_url();
            self.ai_channel_name
                .update(c, |i, c| i.set_value(name, w, c));
            self.ai_base_url.update(c, |i, c| {
                i.set_placeholder(default_url, w, c);
                i.set_value(url, w, c);
            });
            self.ai_api_key.update(c, |i, c| i.set_value("", w, c));
            self.ai_custom_model_input
                .update(c, |i, c| i.set_value("", w, c));
            self.ai_model_filter_input
                .update(c, |i, c| i.set_value("", w, c));
            self.ai_fetched_models_scroll
                .set_offset(point(px(0.), px(0.)));
            self.load_ai_api_key_for_channel(&ch_id, w, c);
        }
    }

    /// Sync AI Settings `InputState` controls from `self.prefs.ai` and reload Keyring statuses.
    pub(super) fn sync_ai_inputs_from_prefs(&mut self, w: &mut Window, c: &mut Context<Self>) {
        self.prefs.ai.ensure_valid_bindings();
        let expanded_valid = self
            .ai_expanded_channel
            .as_deref()
            .is_some_and(|id| self.prefs.ai.channel(id).is_some());
        if !expanded_valid {
            self.ai_expanded_channel = self
                .prefs
                .ai
                .resolved_primary()
                .map(|(ch, _)| ch.id.clone())
                .or_else(|| self.prefs.ai.channels.first().map(|ch| ch.id.clone()));
        }
        let sys_prompt = self.prefs.ai.system_prompt.clone();
        self.ai_system_prompt
            .update(c, |i, c| i.set_value(sys_prompt, w, c));
        self.load_expanded_channel_inputs(w, c);
        self.refresh_all_ai_channel_key_status(c);
    }

    pub(super) fn toggle_ai_enabled(&mut self, c: &mut Context<Self>) {
        self.prefs.ai.enabled = !self.prefs.ai.enabled;
        if !self.prefs.ai.enabled {
            self.cancel_ai_probe(c);
        }
        self.sync_writers_preferences(c);
        c.notify();
        self.persist_preferences(c);
    }

    /// Toggle accordion expansion for a channel card (flushing any unsaved key first).
    pub(super) fn toggle_expand_ai_channel(
        &mut self,
        channel_id: String,
        w: &mut Window,
        c: &mut Context<Self>,
    ) {
        self.persist_ai_api_key(c);
        if self.ai_expanded_channel.as_deref() == Some(channel_id.as_str()) {
            self.ai_expanded_channel = None;
            c.notify();
            return;
        }
        if self.prefs.ai.channel(&channel_id).is_some() {
            self.ai_expanded_channel = Some(channel_id);
            self.load_expanded_channel_inputs(w, c);
            c.notify();
        }
    }

    /// Create a new channel from a curated preset and expand it immediately for editing.
    pub(super) fn add_ai_channel(
        &mut self,
        preset: AiProviderPresetId,
        w: &mut Window,
        c: &mut Context<Self>,
    ) {
        self.persist_ai_api_key(c);
        self.font_picker = None;
        let label = crate::i18n::t(self.prefs.language).ai_preset_label(preset);
        if let Some(new_id) = self.prefs.ai.add_channel_from_preset(preset, label) {
            self.ai_expanded_channel = Some(new_id);
            self.load_expanded_channel_inputs(w, c);
            c.notify();
            self.persist_preferences(c);
        }
    }

    /// Delete a configured channel (preserving at least one channel) and purge its Keyring key.
    pub(super) fn delete_ai_channel(
        &mut self,
        channel_id: String,
        w: &mut Window,
        c: &mut Context<Self>,
    ) {
        if self.prefs.ai.channels.len() <= 1 {
            return;
        }
        if self.ai_expanded_channel.as_deref() != Some(channel_id.as_str()) {
            self.persist_ai_api_key(c);
        }
        let before = self.prefs.ai.channels.len();
        self.prefs.ai.channels.retain(|ch| ch.id != channel_id);
        if self.prefs.ai.channels.len() == before {
            return;
        }
        if self.ai_probe_channel_id.as_deref() == Some(channel_id.as_str()) {
            self.cancel_ai_probe(c);
        }
        if self
            .ai_probe_status
            .as_ref()
            .is_some_and(|(id, _, _)| id == &channel_id)
        {
            self.ai_probe_status = None;
        }
        if self
            .ai_models_status
            .as_ref()
            .is_some_and(|(id, _, _)| id == &channel_id)
        {
            self.ai_models_status = None;
        }
        self.ai_channel_keys_saved.remove(&channel_id);
        self.ai_fetched_by_channel.remove(&channel_id);

        // Cleanly delete its secret from the OS Keyring.
        let secret_name = ai_api_key_secret_name(&channel_id);
        if self.ephemeral {
            let _ = self.secrets.delete(&secret_name);
        } else {
            let secrets = self.secrets.clone();
            c.background_executor()
                .spawn(async move {
                    let _ = secrets.delete(&secret_name);
                })
                .detach();
        }

        self.prefs.ai.ensure_valid_bindings();
        if self.ai_expanded_channel.as_deref() == Some(channel_id.as_str()) {
            self.ai_expanded_channel = self
                .prefs
                .ai
                .resolved_primary()
                .map(|(ch, _)| ch.id.clone());
            self.load_expanded_channel_inputs(w, c);
        }
        c.notify();
        self.persist_preferences(c);
    }

    pub(super) fn toggle_ai_channel_enabled(&mut self, channel_id: String, c: &mut Context<Self>) {
        if let Some(ch) = self.prefs.ai.channel_mut(&channel_id) {
            ch.enabled = !ch.enabled;
            self.prefs.ai.ensure_valid_bindings();
            c.notify();
            self.persist_preferences(c);
        }
    }

    pub(super) fn set_ai_channel_protocol(
        &mut self,
        channel_id: String,
        protocol: AiProtocol,
        c: &mut Context<Self>,
    ) {
        if let Some(ch) = self.prefs.ai.channel_mut(&channel_id)
            && ch.protocol != protocol
        {
            ch.protocol = protocol;
            if self
                .ai_probe_status
                .as_ref()
                .is_some_and(|(id, _, _)| id == &channel_id)
            {
                self.ai_probe_status = None;
            }
            c.notify();
            self.persist_preferences(c);
        }
    }

    pub(super) fn reset_ai_channel_base_url(
        &mut self,
        channel_id: String,
        w: &mut Window,
        c: &mut Context<Self>,
    ) {
        let Some(ch) = self.prefs.ai.channel_mut(&channel_id) else {
            return;
        };
        let def = ch.preset.default_base_url();
        ch.base_url.clear();
        if self.ai_expanded_channel.as_deref() == Some(channel_id.as_str()) {
            self.ai_base_url.update(c, |i, c| i.set_value(def, w, c));
        }
        if self
            .ai_probe_status
            .as_ref()
            .is_some_and(|(id, _, _)| id == &channel_id)
        {
            self.ai_probe_status = None;
        }
        c.notify();
        self.persist_preferences(c);
    }

    /// Toggle whether `model` is included in `channel_id`'s curated model list.
    pub(super) fn toggle_ai_channel_model(
        &mut self,
        channel_id: String,
        model: String,
        c: &mut Context<Self>,
    ) {
        let trimmed = model.trim().to_owned();
        if trimmed.is_empty() {
            return;
        }
        let Some(ch) = self.prefs.ai.channel_mut(&channel_id) else {
            return;
        };
        let was_empty = ch.models.is_empty();
        let added = ch.toggle_model(&trimmed);
        if added && was_empty && self.prefs.ai.primary_channel_id == channel_id {
            self.prefs.ai.primary_model = trimmed;
        }
        c.notify();
        self.persist_preferences(c);
    }

    /// Add a custom model ID typed in `ai_custom_model_input` to `channel_id`.
    pub(super) fn add_custom_ai_model_from_input(
        &mut self,
        channel_id: String,
        w: &mut Window,
        c: &mut Context<Self>,
    ) {
        let raw = self.ai_custom_model_input.read(c).value().trim().to_owned();
        if raw.is_empty() {
            return;
        }
        if let Some(ch) = self.prefs.ai.channel_mut(&channel_id) {
            let was_empty = ch.models.is_empty();
            ch.add_model(&raw);
            if was_empty && self.prefs.ai.primary_channel_id == channel_id {
                self.prefs.ai.primary_model = raw;
            }
        }
        self.ai_custom_model_input
            .update(c, |i, c| i.set_value("", w, c));
        c.notify();
        self.persist_preferences(c);
    }

    /// Select all currently filtered fetched models for `channel_id`.
    pub(super) fn select_filtered_ai_models(&mut self, channel_id: String, c: &mut Context<Self>) {
        let query = self
            .ai_model_filter_input
            .read(c)
            .value()
            .trim()
            .to_lowercase();
        let Some(fetched) = self.ai_fetched_by_channel.get(&channel_id).cloned() else {
            return;
        };
        let mut first_added: Option<String> = None;
        if let Some(ch) = self.prefs.ai.channel_mut(&channel_id) {
            let was_empty = ch.models.is_empty();
            for m in fetched {
                if query.is_empty() || m.to_lowercase().contains(&query) {
                    ch.add_model(&m);
                }
            }
            if was_empty {
                first_added = ch.models.first().cloned();
            }
        } else {
            return;
        }
        if let Some(first) = first_added
            && self.prefs.ai.primary_channel_id == channel_id
        {
            self.prefs.ai.primary_model = first;
        }
        c.notify();
        self.persist_preferences(c);
    }

    /// Clear all curated models for `channel_id`.
    pub(super) fn clear_ai_channel_models(&mut self, channel_id: String, c: &mut Context<Self>) {
        if let Some(ch) = self.prefs.ai.channel_mut(&channel_id) {
            ch.models.clear();
            c.notify();
            self.persist_preferences(c);
        }
    }

    /// Bind primary or fast model to an explicit `(channel_id, model)` pair (or clear fast when empty).
    pub(super) fn bind_ai_model(
        &mut self,
        channel_id: String,
        model: String,
        fast: bool,
        c: &mut Context<Self>,
    ) {
        let trimmed = model.trim().to_owned();
        if fast {
            if trimmed.is_empty() {
                self.prefs.ai.fast_channel_id.clear();
                self.prefs.ai.fast_model.clear();
            } else {
                self.prefs.ai.fast_channel_id = channel_id;
                self.prefs.ai.fast_model = trimmed;
            }
        } else if !trimmed.is_empty() {
            if let Some(ch) = self.prefs.ai.channel_mut(&channel_id) {
                // Ensure the chosen model is recorded under its channel.
                ch.add_model(&trimmed);
            }
            self.prefs.ai.primary_channel_id = channel_id;
            self.prefs.ai.primary_model = trimmed;
            self.ai_probe_status = None;
        }
        self.font_picker = None;
        c.notify();
        self.persist_preferences(c);
    }

    fn apply_fetched_ai_models_for_channel(
        &mut self,
        channel_id: String,
        models: Vec<String>,
        c: &mut Context<Self>,
    ) {
        let count = models.len();
        if let Some(first) = models.first().cloned()
            && let Some(ch) = self.prefs.ai.channel_mut(&channel_id)
        {
            // For channels without curated models (or untouched preset defaults),
            // make the first live model immediately ready without clobbering user picks.
            let is_untouched_default = ch.models.is_empty()
                || (ch.models.len() == 1
                    && ch.models[0] == ch.preset.default_model()
                    && !models.iter().any(|m| m == &ch.models[0]));
            if is_untouched_default {
                ch.models.clear();
                ch.add_model(&first);
                if self.prefs.ai.primary_channel_id == channel_id {
                    self.prefs.ai.primary_model = first;
                }
                self.persist_preferences(c);
            }
        }
        self.ai_fetched_by_channel
            .insert(channel_id.clone(), models);
        self.ai_models_status = Some((
            channel_id,
            true,
            crate::i18n::t(self.prefs.language).ai_models_fetched(count),
        ));
        c.notify();
    }

    #[cfg(feature = "render-check")]
    pub fn complete_ai_models_fixture(&mut self, models: &[&str], c: &mut Context<Self>) -> String {
        let ch_id = self
            .ai_expanded_channel
            .clone()
            .unwrap_or_else(|| self.prefs.ai.primary_channel_id.clone());
        self.apply_fetched_ai_models_for_channel(
            ch_id,
            models.iter().map(|m| (*m).to_owned()).collect(),
            c,
        );
        self.prefs
            .ai
            .resolved_primary()
            .map(|(_, m)| m)
            .unwrap_or_default()
    }

    #[cfg(feature = "render-check")]
    pub fn add_ai_channel_fixture(
        &mut self,
        preset: AiProviderPresetId,
        w: &mut Window,
        c: &mut Context<Self>,
    ) -> String {
        self.add_ai_channel(preset, w, c);
        self.ai_expanded_channel.clone().unwrap_or_default()
    }

    #[cfg(feature = "render-check")]
    pub fn ai_fetched_models_max_scroll_y(&self) -> f32 {
        f32::from(self.ai_fetched_models_scroll.max_offset().y)
    }

    #[cfg(feature = "render-check")]
    pub fn active_ai_primary_target(&self) -> (String, String) {
        self.prefs
            .ai
            .resolved_primary()
            .map(|(ch, m)| (ch.id.clone(), m))
            .unwrap_or_default()
    }

    #[cfg(feature = "render-check")]
    pub fn seed_ai_drawer_models_fixture(
        &mut self,
        ch0_models: &[&str],
        ch1_models: &[&str],
        c: &mut Context<Self>,
    ) {
        if let Some(ch0) = self.prefs.ai.channels.get_mut(0) {
            ch0.models = ch0_models.iter().map(|s| (*s).to_owned()).collect();
        }
        if let Some(ch1) = self.prefs.ai.channels.get_mut(1) {
            ch1.models = ch1_models.iter().map(|s| (*s).to_owned()).collect();
        }
        if let Some(ch0) = self.prefs.ai.channels.first() {
            self.prefs.ai.primary_channel_id = ch0.id.clone();
            if let Some(first) = ch0.models.first() {
                self.prefs.ai.primary_model = first.clone();
            }
        }
        c.notify();
    }

    /// Flush any just-typed Base URL for the expanded channel into `self.prefs.ai` before network calls.
    fn flush_expanded_channel_base_url(&mut self, c: &mut Context<Self>) {
        let Some(ch_id) = self.ai_expanded_channel.clone() else {
            return;
        };
        let val = self.ai_base_url.read(c).value().trim().to_owned();
        if let Some(ch) = self.prefs.ai.channel_mut(&ch_id) {
            let def = ch.preset.default_base_url();
            let normalized = if val == def { String::new() } else { val };
            if ch.base_url != normalized {
                ch.base_url = normalized;
                self.persist_preferences(c);
            }
        }
    }

    /// Actively fetch a specific channel's live `/models` list on a background worker.
    pub(super) fn fetch_ai_models_for_channel(
        &mut self,
        channel_id: String,
        c: &mut Context<Self>,
    ) {
        if self.ai_models_busy {
            return;
        }
        self.flush_expanded_channel_base_url(c);
        self.persist_ai_api_key(c);
        self.ai_models_generation = self.ai_models_generation.wrapping_add(1);
        let generation = self.ai_models_generation;
        self.ai_models_busy = true;
        self.ai_models_channel_id = Some(channel_id.clone());
        self.ai_models_status = None;
        c.notify();

        let ai_prefs = self.prefs.ai.clone();
        let secrets = self.effective_ai_secret_store(c);
        let abort = AbortHandle::new();
        let worker_ch_id = channel_id.clone();
        let worker = c.background_executor().spawn(async move {
            let mgr = AiManager::new(ai_prefs, secrets);
            mgr.list_models_for_channel(&worker_ch_id, &abort)
        });

        c.spawn(async move |this, c| {
            let result = worker.await;
            let _ = this.update(c, |s, c| {
                if s.ai_models_generation != generation {
                    return;
                }
                s.ai_models_busy = false;
                s.ai_models_channel_id = None;
                match result {
                    Ok(models) => s.apply_fetched_ai_models_for_channel(channel_id, models, c),
                    Err(err) => {
                        s.ai_models_status = Some((channel_id, false, err.to_string()));
                    }
                }
                c.notify();
            });
        })
        .detach();
    }

    pub(super) fn set_ai_temperature(&mut self, temp_x100: u16, c: &mut Context<Self>) {
        self.prefs.ai.temperature_x100 = temp_x100.min(200);
        c.notify();
        self.persist_preferences(c);
    }

    pub(super) fn cancel_ai_probe(&mut self, c: &mut Context<Self>) {
        if let Some(handle) = self.ai_probe_abort.take() {
            handle.abort();
        }
        let ch_id = self.ai_probe_channel_id.take();
        if self.ai_probe_busy {
            self.ai_probe_busy = false;
            if let Some(id) = ch_id {
                self.ai_probe_status = Some((
                    id,
                    false,
                    crate::i18n::t(self.prefs.language)
                        .notice_probe_cancelled
                        .into(),
                ));
            }
            c.notify();
        }
    }

    /// Run a live streaming connectivity test against a specific AI channel on a background worker.
    pub(super) fn probe_ai_channel(&mut self, channel_id: String, c: &mut Context<Self>) {
        if self.ai_probe_busy {
            self.cancel_ai_probe(c);
            return;
        }
        self.flush_expanded_channel_base_url(c);
        self.persist_ai_api_key(c);

        let abort = AbortHandle::new();
        self.ai_probe_busy = true;
        self.ai_probe_channel_id = Some(channel_id.clone());
        self.ai_probe_abort = Some(abort.clone());
        self.ai_probe_status = None;
        c.notify();

        let ai_prefs = self.prefs.ai.clone();
        let secrets = self.effective_ai_secret_store(c);
        let worker_ch_id = channel_id.clone();
        let worker = c.background_executor().spawn(async move {
            let mgr = AiManager::new(ai_prefs, secrets);
            mgr.probe_channel(&worker_ch_id, None, &abort)
        });

        c.spawn(async move |this, c| {
            let result = worker.await;
            let _ = this.update(c, |s, c| {
                s.ai_probe_busy = false;
                s.ai_probe_channel_id = None;
                s.ai_probe_abort = None;
                let t = crate::i18n::t(s.prefs.language);
                let (ok, msg) = match result {
                    Ok(info) => (
                        true,
                        t.ai_probe_ok(info.latency_ms, &info.model, &info.reply_preview),
                    ),
                    Err(AiError::Cancelled) => (false, t.notice_probe_cancelled.into()),
                    Err(err) => (false, err.to_string()),
                };
                s.ai_probe_status = Some((channel_id, ok, msg));
                c.notify();
            });
        })
        .detach();
    }

    /// Stream an in-editor Inline AI rewrite or Ghost Ink continuation on a background
    /// thread and coalesce token deltas back to the target `Writer` at ~40fps.
    pub(super) fn dispatch_writer_ai_stream(&mut self, job: WriterAiJob, c: &mut Context<Self>) {
        let WriterAiJob {
            writer,
            generation,
            extra_system,
            messages,
            temperature_cap,
            abort,
            ghost_mode,
        } = job;
        enum Chunk {
            Delta(String),
            Reasoning(String),
            Done(Option<String>),
        }
        let (tx, rx) = mpsc::channel::<Chunk>();
        let ai_prefs = self.prefs.ai.clone();
        let secrets = self.effective_ai_secret_store(c);
        let worker_abort = abort.clone();
        let max_tokens = if ghost_mode { Some(180) } else { None };

        c.background_executor()
            .spawn(async move {
                let mgr = AiManager::new(ai_prefs, secrets);
                let res = mgr.stream(
                    messages,
                    Some(&extra_system),
                    ghost_mode,
                    max_tokens,
                    temperature_cap,
                    &worker_abort,
                    &mut |ev| match ev {
                        StreamEvent::Delta(s) => {
                            let _ = tx.send(Chunk::Delta(s));
                        }
                        StreamEvent::ReasoningDelta(s) => {
                            let _ = tx.send(Chunk::Reasoning(s));
                        }
                        StreamEvent::Done(_) => {}
                    },
                );
                let err_msg = match res {
                    Ok(_) => None,
                    Err(AiError::Cancelled) => Some(String::new()),
                    Err(e) => Some(e.to_string()),
                };
                let _ = tx.send(Chunk::Done(err_msg));
            })
            .detach();

        let weak_writer = writer.downgrade();
        let poll_abort = abort;
        c.spawn(async move |this, cx| {
            let mut finished = false;
            while !finished {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(24))
                    .await;
                if weak_writer.upgrade().is_none() {
                    poll_abort.abort();
                    break;
                }
                let mut delta_buf = String::new();
                let mut reason_buf = String::new();
                let mut done_err: Option<Option<String>> = None;
                loop {
                    match rx.try_recv() {
                        Ok(Chunk::Delta(s)) => delta_buf.push_str(&s),
                        Ok(Chunk::Reasoning(s)) => reason_buf.push_str(&s),
                        Ok(Chunk::Done(err)) => {
                            done_err = Some(err);
                            finished = true;
                            break;
                        }
                        Err(mpsc::TryRecvError::Empty) => break,
                        Err(mpsc::TryRecvError::Disconnected) => {
                            done_err = Some(None);
                            finished = true;
                            break;
                        }
                    }
                }
                if !delta_buf.is_empty() || !reason_buf.is_empty() {
                    let _ = weak_writer.update(cx, |w, cx| {
                        if ghost_mode {
                            if !delta_buf.is_empty() {
                                w.on_ghost_ink_delta(generation, &delta_buf, cx);
                            }
                        } else {
                            if !reason_buf.is_empty() {
                                w.on_inline_ai_delta(generation, &reason_buf, true, cx);
                            }
                            if !delta_buf.is_empty() {
                                w.on_inline_ai_delta(generation, &delta_buf, false, cx);
                            }
                        }
                    });
                }
                if let Some(err) = done_err {
                    // Empty string sentinel means user cancelled cleanly; don't show error banner.
                    let clean_err = err.filter(|m| !m.is_empty());
                    let _ = weak_writer.update(cx, |w, cx| {
                        if ghost_mode {
                            w.on_ghost_ink_finish(generation, clean_err.clone(), cx);
                        } else {
                            w.on_inline_ai_finish(generation, clean_err.clone(), cx);
                        }
                    });
                    if ghost_mode && let Some(msg) = clean_err {
                        let _ = this.update(cx, |s, cx| {
                            s.notice = Some(msg);
                            cx.notify();
                        });
                    }
                }
            }
        })
        .detach();
    }
}

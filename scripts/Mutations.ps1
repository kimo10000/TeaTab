#Requires -Version 7.2
# Each mutant has to compile and fail its named assertion. A missing test or
# compiler error is an infrastructure error, not a detected mutation.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false # Expected nonzero test exits are verified below.
Set-StrictMode -Version Latest
$root = (Resolve-Path "$PSScriptRoot/..").Path
$work = Join-Path ([IO.Path]::GetTempPath()) ("teatab-mutants-" + [guid]::NewGuid().ToString("N"))
$null = New-Item -ItemType Directory -Path $work
try {
    foreach ($part in 'Cargo.toml','Cargo.lock','assets','src','build.rs') {
        Copy-Item -LiteralPath (Join-Path $root $part) -Destination $work -Recurse
    }
    $mutations = @(
        @('metrics.rs','sample == reply','true','metrics::monitor_tests::changing_or_ambiguous_frame_owners_discard_the_entire_sample'),
        @('metrics.rs','frames.len() != 1','false','metrics::monitor_tests::renderer_attribution_requires_one_unambiguous_owner'),
        @('metrics.rs','baseline as i128 - value as i128','value as i128 - baseline as i128','metrics::monitor_tests::savings_preserve_growth_and_missing_samples'),
        @('metrics.rs','now >= after','true','metrics::monitor_tests::savings_preserve_growth_and_missing_samples'),
        @('metrics.rs','old.created != new.created','false','metrics::tests::cpu_rejects_partial_recycled_or_inconsistent_process_sets'),
        @('metrics.rs','* f64::from(logical)','* 1.0','metrics::tests::cpu_follows_elapsed_time_and_processor_capacity'),
        @('updates.rs','c != 0x20','c != 0x09','updates::tests::inno_version_fields_use_fixed_width_space_padding'),
        @('updates.rs','if self.1.load(', 'if !self.1.load(', 'updates::tests::cancelling_an_active_transfer_rejects_the_next_chunk'),
        @('updates.rs','&& bytes == self.size', '&& bytes != self.size', 'updates::tests::a_download_requires_a_newer_release_and_the_exact_size_and_digest'),
        @('updates.rs','Some(sha256) == self.digest', 'Some(sha256) != self.digest', 'updates::tests::a_download_requires_a_newer_release_and_the_exact_size_and_digest'),
        @('updates.rs','self.version.newer() &&', 'true &&', 'updates::tests::a_download_requires_a_newer_release_and_the_exact_size_and_digest'),
        @('updates.rs','self.automatic &&', 'true &&', 'updates::tests::scheduling_requires_consent_and_rejects_stale_writes'),
        @('updates.rs','path.starts_with(', 'path.contains(', 'updates::tests::redirects_have_one_exact_origin_and_asset_path'),
        @('private_dir.rs','.chain([500; 14])', '.chain([500; 0])', 'private_dir::tests::a_delayed_runtime_release_is_retried_without_delaying_normal_exits'),
        @('updates.rs','private || self.busy()', 'self.busy()', 'updates::tests::manual_checks_are_single_flight_and_handle_failed_retries'),
        @('updates.rs','match self.cmp(&local)', 'match local.cmp(&self)', 'updates::tests::use_numeric_order_and_never_offer_a_downgrade'),
        @('updates.rs','|| r.prerelease', '|| false', 'updates::tests::reject_ambiguous_foreign_or_incomplete_releases'),
        @('updates.rs','asset.browser_download_url !=', 'asset.browser_download_url ==', 'updates::tests::use_numeric_order_and_never_offer_a_downgrade'),
        @('profile.rs','config.auto_update = options.auto_update;', 'config.auto_update = false;', 'profile::tests::list_options_preserve_the_stable_filter_profile_in_both_directions'),
        @('lists.rs','if !load(dir).is_err_and','if load(dir).is_err_and','lists::tests::recovery_preserves_bad_data_and_refuses_to_move_working_lists'),
        @('blocking.rs','inputs.into_iter().rev().filter','inputs.into_iter().filter','blocking::tests::imported_selectors_survive_large_generic_subscriptions'),
        @('lists.rs','data.text[source as usize].clear();','let _ = source;','lists::tests::custom_rules_are_copied_and_stale_updates_never_overwrite_them'),
        @('lists.rs','now.saturating_sub(self.updated[s as usize]) >= REFRESH','now.saturating_sub(self.updated[s as usize]) > REFRESH','lists::tests::failed_downloads_and_partial_lists_preserve_both_subscriptions'),
        @('blocking.rs','!config.cosmetics','false','blocking::tests::selectors_respect_cosmetic_exceptions_and_never_execute_list_text'),
        @('retention.rs','edge == (to, dest)','edge == (dest, to)','retention::tests::the_same_trace_can_favor_either_policy'),
        @('retention.rs','self.recent.pop_front();','self.recent.pop_back();','retention::tests::the_window_forgets_old_transitions_and_closed_tabs'),
        @('navigation.rs','self.initial_done.set(true);','self.initial_done.set(false);','navigation::tests::initial_subrequests_can_use_only_the_first_pending_document_get'),
        @('blocking.rs','self.settings.borrow().exceptions.contains(&host)','false','blocking::tests::disabled_and_excepted_sites_do_not_load_the_engine'),
        @('blocking.rs','!self.settings.borrow().disabled','true','blocking::tests::disabled_and_excepted_sites_do_not_load_the_engine'),
        @('blocking.rs','block && respond()','block','blocking::tests::malformed_sources_and_failed_interception_never_count_as_blocked'),
        @('blocking.rs','!matches!(method, "GET" | "HEAD")','false','blocking::tests::resource_types_and_method_are_part_of_the_decision'),
        @('profile.rs','filtering(dir)? != *previous','false','profile::tests::filtering_is_isolated_validated_and_uses_stale_write_protection'),
        @('profile.rs','!Preferences::load(dir)?.history','false','profile::tests::pause_remove_and_clear_history_never_touch_other_profiles'),
        @('profile.rs','self.pending.is_some() ||','false ||','profile::tests::restart_keeps_order_skips_unsafe_links_and_protects_crash_record'),
        @('profile.rs','s.validate()?;', 'let _ = s;', 'profile::tests::malformed_snapshots_are_never_replayed_or_overwritten'),
        @('permissions.rs','origin(top).as_ref() != Some(&key)','false','permissions::tests::grants_require_the_exact_top_level_origin_and_type'),
        @('navigation.rs','self.waiting.replace(false)','true','navigation::tests::subframes_never_replace_top_level_request_evidence'),
        @('bookmarks.rs','*b == item', 'b.url == item.url','bookmarks::tests::portable_folders_merge_by_url_and_never_overwrite_files'),
        @('bookmarks.rs','!navigation::allowed(raw)', 'false', 'bookmarks::tests::bookmark_storage_rejects_unsafe_and_partial_records'),
        @('bookmarks.rs','lock.try_lock()?;', 'let _ = lock;', 'bookmarks::tests::another_writer_cannot_be_overwritten_while_it_holds_the_lock'),
        @('bookmarks.rs','displayed.iter()', 'read(profile)?.iter()', 'bookmarks::tests::stale_star_never_reverses_another_windows_edit'),
        @('bookmarks.rs','items.remove(i);', 'let _ = i;', 'bookmarks::tests::save_reopen_and_remove_only_the_selected_link'),
        @('budget.rs','(total / 8).min(available / 4)','total / 8','budget::tests::automatic_budget_tracks_total_and_available_memory_in_steps'),
        @('lifecycle.rs','self.budget.target(physical)','self.budget.target(None)','lifecycle::tests::automatic_pressure_requires_both_readings_and_never_shortens_deadlines'),
        @('lifecycle.rs','State::Waking(now + Duration::from_secs(10))','*self','lifecycle::tests::unavailable_resume_invalidates_the_pending_ticket_before_retry'),
        @('lifecycle.rs','warm <= self.warm_limit','warm < self.warm_limit','lifecycle::tests::only_the_oldest_eligible_background_page_can_sleep'),
        @('lifecycle.rs','*self != Self::Suspending(ticket)','false','lifecycle::tests::stale_suspension_cannot_change_a_live_tab'),
        @('lifecycle.rs','bytes > limit - limit / 10','bytes > limit','lifecycle::tests::pressure_has_hysteresis_and_requires_resident_data'),
        @('sites.rs','self.0.contains(&key)','false','sites::tests::background_exceptions_follow_the_host_across_urls_and_ports'),
        @('navigation.rs','u.username().is_empty()', 'true', 'navigation::tests::blocks_non_web_targets_and_credentials'),
        @('navigation.rs','"https" | "http"', '"https" | "http" | "file"', 'navigation::tests::blocks_non_web_targets_and_credentials'),
        @('navigation.rs','url::Host::Domain(name) => name == "localhost"', 'url::Host::Domain(name) => name.starts_with("127.") || name == "localhost"', 'navigation::tests::loopback_defaults_never_apply_to_external_names')
    )
    if ($IsWindows) {
        $mutations += ,@('app/management.rs','duration_since(start) <','duration_since(start) <=','app::management::tests::a_late_confirmation_or_a_crash_cannot_advance_a_command')
        $mutations += ,@('app/management.rs','self.view == tab.view_id','true','app::management::tests::queued_work_cannot_follow_a_reused_slot_or_revisited_tab')
        $mutations += ,@('app/management.rs','&& self.state == tab.state','&& true','app::management::tests::queued_work_cannot_follow_a_reused_slot_or_revisited_tab')
        $mutations += ,@('app/management.rs','&& !self.back','&& true','app::management::tests::manual_unload_cannot_override_existing_vetoes')
        $mutations += ,@('app/management.rs','now >= until','true','app::management::tests::manual_unload_cannot_override_existing_vetoes')
        $mutations += ,@('app.rs','self.session_url.take();','let _ = self.session_url.as_ref();','app::tests::same_address_needs_fresh_evidence_after_navigation')
        $mutations += ,@('app.rs','self.session_url = None;', 'let _ = self.session_url.as_ref();','app::tests::changing_source_drops_the_preceding_session_address')
        $mutations += ,@('memory.rs','pids.get(&parent)','pids.get(&root)','memory::tests::includes_host_and_deep_children_only_once')
        $mutations += ,@('memory.rs','entry.0 >= *start','true','memory::tests::stale_parent_link_cannot_inflate_the_budget')
        $mutations += ,@('memory.rs','entry.0 > snapshot_time','false','memory::tests::replaced_process_invalidates_the_reading')
        $mutations += ,@('app.rs','submitted?;', 'let _ = submitted;', 'app::tests::rejected_navigation_preserves_address_without_querying_the_failed_controller')
        $mutations += ,@('app.rs','!self.protected','true','app::tests::suspension_respects_activity_protection_and_retry_delay')
        $mutations += ,@('app.rs','&& !self.site_protected','&& true','app::tests::protection_cancels_queued_eviction_and_survives_switches_but_follows_the_host')
        $mutations += ,@('app.rs','self.view_id == view','true','app::tests::close_requires_the_same_hidden_generation_and_ticket')
        $mutations += ,@('app.rs','!self.forward','true','app::tests::history_or_protection_prevents_automatic_discard')
        $mutations += ,@('activity.rs','method != "GET"','false','activity::tests::require_one_confirmed_read_only_document')
        $mutations += ,@('activity.rs','!matches!(method, "GET" | "HEAD")','false','activity::tests::transfers_and_activity_block_eviction_for_this_view')
    }
    foreach ($mutation in $mutations) {
        $file,$before,$after,$test = $mutation
        $source = Join-Path $work "src/$file"
        $text = [IO.File]::ReadAllText($source)
        if ([regex]::Matches($text, [regex]::Escape($before)).Count -ne 1) {
            throw "Mutation target changed in $file ($before)"
        }
        try {
            [IO.File]::WriteAllText($source,$text.Replace($before,$after))
            $output = & cargo test --locked --manifest-path "$work/Cargo.toml" --target-dir "$work/target" --bin TeaTab $test -- --exact 2>&1 | Out-String
            if ($LASTEXITCODE -eq 0 -or !$output.Contains("test $test ... FAILED") -or !$output.Contains("test result: FAILED")) {
                throw "Undetected mutation or test harness error in $file ($before) $output"
            }
            Write-Host "Mutation detected by $test ($before)"
        } finally {
            [IO.File]::WriteAllText($source,$text)
        }
    }
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force
}
exit 0

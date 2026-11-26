//! Mode B — Frost Ceramic `防漏与环境` view (3 pure defense sub-tabs, ZERO Mihomo mutation).
//!
//! Sub-tabs:
//! 1. `防漏护盾与雷达` (`EnvSubTab::Shield`): 4-vector leak shield + direct-leak & MCP radar
//! 2. `反重力代理注入` (`EnvSubTab::Antigravity`): 2×2 diagnostics + plain-language explanation + hot-repair
//! 3. `时区与区域指纹` (`EnvSubTab::Timezone`): pure Windows TZ & locale alignment (no proxy switching)

use crate::app::{ActionScope, AppController, ConsoleWindowView, EnvSubTab};
use crate::assets::brand_icon_scaled;
use crate::demo::now_unix_secs;
use crate::motion::PageChoreo;
use crate::protocol::{
    AntigravityProxyStatus, MihomoStatus, PipeRequest, UpdateCheckPhase, UpdateSummary,
    mask_ip_str, mask_ips_in_text,
};
use crate::state::{NavSection, project_antigravity_proxy_card};
use crate::theme::{BadgeTone, ThemePalette};
use crate::views::shared::{ag_diag_tile, labeled_field, page_guide_card, switch_row_gated};
use crate::widgets::controls::{
    ButtonKind, action_button, bento_card_bloom, inset_box, mono_tabular, offset_pane,
    pulse_status_dot, spinning_action_button, spinning_ui_icon, status_dot, status_pill,
    subtab_bar, subtab_item, toggle_switch, tone_tag,
};
use gpui::{
    Context, Div, Entity, FontWeight, MouseButton, SharedString, div, prelude::*, px, rgb, rgba,
};

fn mask_windows_user_path(path: &str) -> String {
    let lower = path.to_ascii_lowercase();
    for marker in ["\\users\\", "/users/"] {
        if let Some(pos) = lower.find(marker) {
            let start = pos + marker.len();
            if path.is_char_boundary(start)
                && let Some(rest) = path.get(start..)
            {
                let end_rel = rest.find(['\\', '/']).unwrap_or(rest.len());
                if end_rel > 0 {
                    let mut out = String::with_capacity(path.len());
                    out.push_str(&path[..start]);
                    out.push_str("***");
                    out.push_str(&rest[end_rel..]);
                    return out;
                }
            }
        }
    }
    path.to_string()
}

pub fn render_environment_page(
    ctrl: Entity<AppController>,
    choreo: PageChoreo,
    subtab_dx: f32,
    p: &'static ThemePalette,
    cx: &mut Context<ConsoleWindowView>,
) -> Div {
    let ctrl_r = ctrl.read(cx);
    let snap = ctrl_r.snapshot.clone();
    let tab = ctrl_r.env_tab;
    let mask = ctrl_r.privacy_mask;
    let busy = ctrl_r.busy_action;
    let connected = ctrl_r.connected;
    let tripped = snap.as_ref().is_some_and(|s| s.is_tripped());
    let can_act = connected && !busy;

    let cfg = snap.as_ref().map(|s| s.config.clone()).unwrap_or_default();
    let ag_proxy = snap
        .as_ref()
        .map(|s| s.antigravity_proxy.clone())
        .unwrap_or_default();
    let updates = snap.as_ref().map(|s| s.updates.clone()).unwrap_or_default();
    let leak = snap.as_ref().map(|s| s.leak.clone()).unwrap_or_default();
    let shield = snap
        .as_ref()
        .map(|s| s.leak_shield.clone())
        .unwrap_or_default();
    let env = snap.as_ref().map(|s| s.env.clone()).unwrap_or_default();
    let env_applied = snap.as_ref().and_then(|s| s.env_applied.clone());
    let mihomo = snap.as_ref().map(|s| s.mihomo.clone()).unwrap_or_default();
    let bb_url_in = ctrl_r.inputs.bettbox_url.clone();
    let bb_sec_in = ctrl_r.inputs.bettbox_secret.clone();
    let bb_clear_sec = ctrl_r.drafts.bettbox_clear_secret;
    let bb_dirty = ctrl_r.bettbox_dirty;
    let is_saving_bb = ctrl_r.is_scope_busy(&ActionScope::SaveBettbox);
    let is_saving_slot = ctrl_r.is_scope_busy(&ActionScope::SaveLandingSlot);
    let is_switching_bb = ctrl_r.is_scope_busy(&ActionScope::SwitchBettboxNode);
    let is_fixing_bb_proc = ctrl_r.is_scope_busy(&ActionScope::FixBettboxProc);
    let is_exporting_bb = ctrl_r.is_scope_busy(&ActionScope::ExportBettboxOverride);
    let bb_enabled = ctrl_r.effective_toggle("bb-enabled-sw", cfg.bettbox_enabled);
    let bb_issue =
        bb_enabled && (!mihomo.available || mihomo.find_process_mode.eq_ignore_ascii_case("off"));
    let require_ag_proxy =
        ctrl_r.effective_toggle("env-ag-require-proxy", cfg.require_antigravity_proxy);
    let ag_issue = ag_proxy.installed && require_ag_proxy && !ag_proxy.is_ready_for_launch();
    let is_rechecking = ctrl_r.is_scope_busy(&ActionScope::RecheckAll);
    let is_repairing_ag = ctrl_r.is_scope_busy(&ActionScope::RepairAntigravity);
    let is_syncing_shield = ctrl_r.is_scope_busy(&ActionScope::SyncLeakShield);
    let is_aligning_env = ctrl_r.is_scope_busy(&ActionScope::EnvAlign);

    let quic_on = ctrl_r.effective_toggle("sh-quic", cfg.leak_shield_quic);
    let dns_on = ctrl_r.effective_toggle("sh-dns", cfg.leak_shield_dns_doh);
    let ipv6_on = ctrl_r.effective_toggle("sh-ipv6", cfg.leak_shield_ipv6);
    let leak_watch_on = ctrl_r.effective_toggle("env-leak-watch", cfg.leak_watch);
    let leak_trip_on = ctrl_r.effective_toggle("env-leak-trip", cfg.leak_trip);
    let env_check_on = ctrl_r.effective_toggle("env-check-sw", cfg.env_check);
    let env_align_tz_on = ctrl_r.effective_toggle("env-tz-sw", cfg.env_align_tz);
    let env_align_loc_on = ctrl_r.effective_toggle("env-loc-sw", cfg.env_align_location);
    let shield_unsynced = cfg.leak_shield_quic != shield.quic_blocked
        || cfg.leak_shield_dns_doh != shield.dns_doh_blocked
        || cfg.leak_shield_ipv6 != shield.ipv6_blocked;

    let ctrl_t1 = ctrl.clone();
    let ctrl_t_bb = ctrl.clone();
    let ctrl_t2 = ctrl.clone();
    let ctrl_t3 = ctrl.clone();
    let tabs = div().flex().items_center().child(
        subtab_bar(p)
            .child(
                subtab_item(
                    "env-tab-shield",
                    "防漏护盾与雷达",
                    tab == EnvSubTab::Shield,
                    None,
                    None,
                    p,
                )
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(move |_, _, _, cx| {
                        ctrl_t1.update(cx, |c, cx| {
                            c.env_tab = EnvSubTab::Shield;
                            cx.notify();
                        });
                    }),
                ),
            )
            .child(
                subtab_item(
                    "env-tab-bettbox",
                    "Bettbox 连接器",
                    tab == EnvSubTab::Bettbox,
                    (bb_issue || mihomo.script_sync_needed).then_some(p.badge_warn.dot),
                    None,
                    p,
                )
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(move |_, _, _, cx| {
                        ctrl_t_bb.update(cx, |c, cx| {
                            c.env_tab = EnvSubTab::Bettbox;
                            cx.notify();
                        });
                    }),
                ),
            )
            .child(
                subtab_item(
                    "env-tab-ag",
                    "反重力代理注入",
                    tab == EnvSubTab::Antigravity,
                    ag_issue.then_some(p.badge_fail.dot),
                    None,
                    p,
                )
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(move |_, _, _, cx| {
                        ctrl_t2.update(cx, |c, cx| {
                            c.env_tab = EnvSubTab::Antigravity;
                            cx.notify();
                        });
                    }),
                ),
            )
            .child(
                subtab_item(
                    "env-tab-tz",
                    "时区与区域指纹",
                    tab == EnvSubTab::Timezone,
                    None,
                    None,
                    p,
                )
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(move |_, _, _, cx| {
                        ctrl_t3.update(cx, |c, cx| {
                            c.env_tab = EnvSubTab::Timezone;
                            cx.notify();
                        });
                    }),
                ),
            ),
    );

    let body = match tab {
        EnvSubTab::Shield => {
            let ctrl_q = ctrl.clone();
            let ctrl_d = ctrl.clone();
            let ctrl_v = ctrl.clone();
            let ctrl_sync = ctrl.clone();
            let ctrl_lw = ctrl.clone();
            let ctrl_lt = ctrl.clone();
            let ctrl_scan = ctrl.clone();

            let shield_pill = |label: &'static str, on: bool| -> Div {
                div()
                    .px(px(7.))
                    .py(px(2.5))
                    .rounded(px(6.))
                    .bg(rgb(p.card_bg))
                    .border_1()
                    .border_color(rgb(p.card_border))
                    .text_size(px(10.5))
                    .font_family("Cascadia Mono")
                    .text_color(rgb(if on { p.badge_pass.text } else { p.text_muted }))
                    .child(format!("{} {label}", if on { "●" } else { "○" }))
            };

            let left_shield = bento_card_bloom(p, 16., 14., choreo.tile(0, 0))
                .flex_1()
                .justify_between()
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.text_primary))
                                        .child("四维防漏护盾"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .when(shield_unsynced, |row| {
                                            row.child(tone_tag("待同步", BadgeTone::Warn, p))
                                        })
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(5.5))
                                                .when(shield.enabled, |d| {
                                                    d.child(status_dot(p.badge_pass.dot, 5.5))
                                                })
                                                .child(
                                                    mono_tabular(if shield.enabled {
                                                        format!(
                                                            "生效 {} 条规则",
                                                            shield.active_rules
                                                        )
                                                    } else {
                                                        "未启用".into()
                                                    })
                                                    .text_size(px(11.))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(if shield.enabled {
                                                        p.text_primary
                                                    } else {
                                                        p.text_muted
                                                    })),
                                                ),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    switch_row_gated(
                                        "sh-quic-sw",
                                        "阻断 QUIC (UDP:443)",
                                        "阻止 HTTP/3 绕过代理直连",
                                        quic_on,
                                        can_act,
                                        p,
                                        cx.listener(move |_, _, _, cx| {
                                            let next = !quic_on;
                                            ctrl_q.update(cx, |c, cx| {
                                                c.save_toggle_patch(
                                                    "sh-quic",
                                                    next,
                                                    move |x| x.leak_shield_quic = next,
                                                    "QUIC 护盾已更新",
                                                    cx,
                                                );
                                            });
                                        }),
                                    )
                                    .border_b_1()
                                    .border_color(rgb(p.card_border)),
                                )
                                .child(
                                    switch_row_gated(
                                        "sh-dns-sw",
                                        "阻断 DNS / DoH 直连",
                                        "防止绕过代理向公共 DNS 解析",
                                        dns_on,
                                        can_act,
                                        p,
                                        cx.listener(move |_, _, _, cx| {
                                            let next = !dns_on;
                                            ctrl_d.update(cx, |c, cx| {
                                                c.save_toggle_patch(
                                                    "sh-dns",
                                                    next,
                                                    move |x| x.leak_shield_dns_doh = next,
                                                    "DNS / DoH 护盾已更新",
                                                    cx,
                                                );
                                            });
                                        }),
                                    )
                                    .border_b_1()
                                    .border_color(rgb(p.card_border)),
                                )
                                .child(switch_row_gated(
                                    "sh-ipv6-sw",
                                    "阻断公网 IPv6 直连",
                                    "防止双栈网络下 IPv6 绕过代理",
                                    ipv6_on,
                                    can_act,
                                    p,
                                    cx.listener(move |_, _, _, cx| {
                                        let next = !ipv6_on;
                                        ctrl_v.update(cx, |c, cx| {
                                            c.save_toggle_patch(
                                                "sh-ipv6",
                                                next,
                                                move |x| x.leak_shield_ipv6 = next,
                                                "IPv6 护盾已更新",
                                                cx,
                                            );
                                        });
                                    }),
                                )),
                        )
                        .child(
                            inset_box(p)
                                .px(px(11.))
                                .py(px(9.))
                                .gap(px(6.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .text_size(px(11.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(p.text_primary))
                                                .child("生效范围"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(10.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(rgb(p.text_secondary))
                                                .child("仅限受管 AI 应用"),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .gap(px(5.))
                                        .child(shield_pill("UDP:443 QUIC", quic_on))
                                        .child(shield_pill("DNS:53 & DoH", dns_on))
                                        .child(shield_pill("公网 IPv6", ipv6_on))
                                        .child(shield_pill(
                                            "反重力注入",
                                            ag_proxy.installed && ag_proxy.is_ready_for_launch(),
                                        )),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .line_height(px(15.5))
                                        .text_color(rgb(p.text_secondary))
                                        .child("规则仅绑定受管 AI 客户端，不影响日常联网；撤防或卸载自动清空。"),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pt(px(9.))
                        .border_t_1()
                        .border_color(rgb(p.card_border))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(if shield_unsynced {
                                    p.badge_warn.text
                                } else {
                                    p.text_muted
                                }))
                                .child(if shield_unsynced {
                                    "开关与生效规则不一致，请同步"
                                } else if shield.enabled {
                                    "规则已同步至系统防火墙"
                                } else {
                                    "变更将于布防时自动生效"
                                }),
                        )
                        .child({
                            let can_sync_shield = connected && !is_syncing_shield;
                            spinning_action_button(
                                "env-shield-sync",
                                "icons/ui/refresh.svg",
                                if is_syncing_shield {
                                    "同步中…"
                                } else {
                                    "同步护盾规则"
                                },
                                ButtonKind::Primary,
                                can_sync_shield,
                                is_syncing_shield,
                                p,
                            )
                            .h(px(28.))
                            .when(can_sync_shield, |b| {
                                b.on_mouse_up(
                                    MouseButton::Left,
                                    cx.listener(move |_, _, _, cx| {
                                        ctrl_sync.update(cx, |c, cx| {
                                            c.send_request(
                                                PipeRequest::SyncLeakShield,
                                                Some("四维防漏规则已同步"),
                                                cx,
                                            );
                                        });
                                    }),
                                )
                            })
                        }),
                );

            let mut leak_rows: Vec<Div> = if leak.direct.is_empty() {
                let note_text = if leak.proxied > 0 {
                    format!("{} 条活跃外连均走本地代理", leak.proxied)
                } else if !leak.note.is_empty() {
                    if mask {
                        mask_ips_in_text(&leak.note)
                    } else {
                        leak.note.clone()
                    }
                } else if leak.agent_conns == 0 {
                    "暂无受管客户端活跃外连".to_string()
                } else {
                    "受管客户端流量均经受管通道转发".to_string()
                };
                vec![
                    inset_box(p)
                        .px(px(11.))
                        .py(px(10.))
                        .gap(px(3.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.5))
                                .text_size(px(11.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(p.text_primary))
                                .child(status_dot(p.badge_pass.dot, 5.5))
                                .child("无直连或 MCP 旁路泄露"),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(rgb(p.text_muted))
                                .child(note_text),
                        ),
                ]
            } else {
                leak.direct
                    .iter()
                    .take(6)
                    .map(|c| {
                        let remote = if mask {
                            mask_ip_str(&c.remote)
                        } else {
                            c.remote.clone()
                        };
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(9.))
                            .py(px(6.5))
                            .rounded(px(8.))
                            .bg(rgba(p.badge_fail.bg))
                            .border_1()
                            .border_color(rgba(p.hero_tripped.border))
                            .gap(px(8.))
                            .child(
                                mono_tabular(format!(
                                    "PID {} · {} → {}:{}",
                                    c.pid, c.agent, remote, c.port
                                ))
                                .flex_1()
                                .min_w(px(0.))
                                .truncate()
                                .text_size(px(11.))
                                .text_color(rgb(p.badge_fail.text)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .flex_shrink_0()
                                    .gap(px(5.))
                                    .when(c.is_mcp, |d| {
                                        d.child(
                                            div()
                                                .px(px(6.))
                                                .py(px(1.))
                                                .rounded(px(999.))
                                                .bg(rgb(p.card_bg))
                                                .border_1()
                                                .border_color(rgb(p.card_border))
                                                .text_size(px(10.))
                                                .text_color(rgb(p.text_secondary))
                                                .child("MCP"),
                                        )
                                    })
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(p.badge_fail.text))
                                            .child("直连泄露"),
                                    ),
                            )
                    })
                    .collect()
            };
            if leak.direct_total > 6 {
                leak_rows.push(
                    div()
                        .px(px(9.))
                        .py(px(5.))
                        .text_size(px(10.5))
                        .text_color(rgb(p.text_muted))
                        .child(format!(
                            "其余 {} 条详见「时间线与审计」",
                            leak.direct_total - 6
                        )),
                );
            }

            let scan_hover_bg = p.sidebar_hover_bg;
            let right_radar = bento_card_bloom(p, 16., 14., choreo.tile(0, 1))
                .flex_1()
                .justify_between()
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.text_primary))
                                        .child("直连与 MCP 雷达"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(5.5))
                                        .child(status_dot(
                                            if leak.direct_total > 0 {
                                                p.badge_fail.dot
                                            } else {
                                                p.badge_pass.dot
                                            },
                                            5.5,
                                        ))
                                        .child(
                                            mono_tabular(if leak.direct_total > 0 {
                                                format!("发现 {} 条直连", leak.direct_total)
                                            } else {
                                                "0 直连泄露".into()
                                            })
                                            .text_size(px(11.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(if leak.direct_total > 0 {
                                                p.badge_fail.text
                                            } else {
                                                p.text_primary
                                            })),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    switch_row_gated(
                                        "env-leak-watch",
                                        "直连泄露监测",
                                        "持续监测受管进程及 MCP 子进程外连",
                                        leak_watch_on,
                                        can_act,
                                        p,
                                        cx.listener(move |_, _, _, cx| {
                                            let next = !leak_watch_on;
                                            ctrl_lw.update(cx, |c, cx| {
                                                c.save_toggle_patch(
                                                    "env-leak-watch",
                                                    next,
                                                    move |x| x.leak_watch = next,
                                                    "直连泄露监测已更新",
                                                    cx,
                                                );
                                            });
                                        }),
                                    )
                                    .border_b_1()
                                    .border_color(rgb(p.card_border)),
                                )
                                .child(switch_row_gated(
                                    "env-leak-trip",
                                    "发现直连自动熔断",
                                    "默认仅告警，确认无误报后可开启",
                                    leak_trip_on,
                                    can_act,
                                    p,
                                    cx.listener(move |_, _, _, cx| {
                                        let next = !leak_trip_on;
                                        ctrl_lt.update(cx, |c, cx| {
                                            c.save_toggle_patch(
                                                "env-leak-trip",
                                                next,
                                                move |x| x.leak_trip = next,
                                                "直连自动熔断已更新",
                                                cx,
                                            );
                                        });
                                    }),
                                )),
                        )
                        .child(
                            inset_box(p)
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .px(px(10.))
                                .py(px(7.))
                                .child(
                                    mono_tabular(format!(
                                        "活跃 {} · 代理 {} · 本地 {}",
                                        leak.agent_conns, leak.proxied, leak.local
                                    ))
                                    .text_size(px(11.))
                                    .text_color(rgb(p.text_secondary)),
                                )
                                .child(
                                    mono_tabular(format!("直连 {}", leak.direct_total))
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(if leak.direct_total > 0 {
                                            p.badge_fail.text
                                        } else {
                                            p.text_secondary
                                        })),
                                ),
                        )
                        .child(div().flex().flex_col().gap(px(6.)).children(leak_rows)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pt(px(9.))
                        .border_t_1()
                        .border_color(rgb(p.card_border))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(p.text_muted))
                                .child("自动豁免本机回环与 TUN 网卡"),
                        )
                        .child(
                            div()
                                .id("env-scan-now")
                                .flex()
                                .items_center()
                                .justify_center()
                                .gap(px(5.5))
                                .h(px(28.))
                                .px(px(11.))
                                .rounded(px(9.))
                                .bg(rgb(p.secondary_btn_bg))
                                .border_1()
                                .border_color(rgb(p.secondary_btn_border))
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(p.secondary_btn_text))
                                .when(can_act, |b| {
                                    b.cursor_pointer()
                                        .hover(move |s| s.bg(rgb(scan_hover_bg)))
                                        .active(|s| s.opacity(0.86))
                                        .on_mouse_up(
                                            MouseButton::Left,
                                            cx.listener(move |_, _, _, cx| {
                                                ctrl_scan.update(cx, |c, cx| {
                                                    c.send_request(
                                                        PipeRequest::RecheckNow { target_id: None },
                                                        Some("直连扫描已完成"),
                                                        cx,
                                                    );
                                                });
                                            }),
                                        )
                                })
                                .when(!can_act, |b| b.opacity(0.45))
                                .child(spinning_ui_icon(
                                    "env-scan-now-spin",
                                    "icons/ui/refresh.svg",
                                    12.5,
                                    p.secondary_btn_text,
                                    is_rechecking,
                                ))
                                .child(if is_rechecking {
                                    "扫描中…"
                                } else {
                                    "立即扫描"
                                }),
                        ),
                );

            let shield_guide = page_guide_card(
                "防漏原理",
                "仅约束受管 AI 客户端 · 不影响日常上网",
                &[
                    (
                        "1. 旁路协议封堵",
                        "封锁受管应用的 QUIC、直连 DNS 与公网 IPv6 旁路，强制流量经代理转发。",
                    ),
                    (
                        "2. MCP 子进程监测",
                        "自动识别 AI 工具拉起的 MCP 子进程异常直连并标记来源 PID。",
                    ),
                    (
                        "3. 回环与 TUN 豁免",
                        "自动放行 127.0.0.1、内网与 TUN 网卡流量，撤防或卸载即清空规则。",
                    ),
                ],
                p,
            );

            div()
                .flex()
                .flex_col()
                .w_full()
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .w_full()
                        .gap(px(11.))
                        .child(
                            div()
                                .flex_1()
                                .flex_basis(px(0.))
                                .min_w(px(0.))
                                .flex()
                                .child(left_shield),
                        )
                        .child(
                            div()
                                .flex_1()
                                .flex_basis(px(0.))
                                .min_w(px(0.))
                                .flex()
                                .child(right_radar),
                        ),
                )
                .child(choreo.tile(1, 0).apply(shield_guide))
        }

        EnvSubTab::Bettbox => render_bettbox_connector_page(
            ctrl.clone(),
            &cfg,
            &mihomo,
            bb_url_in,
            bb_sec_in,
            bb_clear_sec,
            bb_dirty,
            can_act,
            is_saving_bb,
            is_saving_slot,
            is_switching_bb,
            is_fixing_bb_proc,
            is_exporting_bb,
            choreo,
            p,
            cx,
        ),
        EnvSubTab::Antigravity => render_antigravity_proxy_card(
            ctrl.clone(),
            AgCardCtx {
                ag: &ag_proxy,
                updates: &updates,
                guard_proxy_port: cfg.proxy_port,
                require_ag_proxy,
                privacy_mask: mask,
                connected,
                tripped,
                can_act,
                is_rechecking,
                is_repairing: is_repairing_ag,
            },
            choreo,
            p,
            cx,
        ),

        EnvSubTab::Timezone => {
            let ctrl_ec = ctrl.clone();
            let ctrl_tz = ctrl.clone();
            let ctrl_loc = ctrl.clone();
            let ctrl_rb = ctrl.clone();
            let ctrl_apply = ctrl.clone();

            let tz_aligned = !env.mismatched();
            let loc_sub = match env_applied.as_ref() {
                Some(ap) if ap.touched_location() => "默认位置：已按出口对齐（已备份）",
                Some(_) => "默认位置：未修改（仅对齐时区）",
                None => "默认位置：系统原始值",
            };
            let main_tz_card = bento_card_bloom(p, 17., 14., choreo.tile(0, 0))
                .flex_1()
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.text_primary))
                                        .child("系统时区与区域对齐"),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(rgb(p.text_muted))
                                        .child("仅对齐本机时区与区域，不修改代理策略"),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.5))
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(if tz_aligned {
                                    p.text_primary
                                } else {
                                    p.badge_warn.text
                                }))
                                .child(status_dot(
                                    if tz_aligned {
                                        p.badge_pass.dot
                                    } else {
                                        p.badge_warn.dot
                                    },
                                    5.5,
                                ))
                                .child(if env.mismatched() {
                                    if env_applied.is_some() {
                                        "出口已变 · 有偏差"
                                    } else {
                                        "与出口有偏差"
                                    }
                                } else if env_applied.is_some() {
                                    "已与出口对齐"
                                } else {
                                    "时区一致"
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(10.))
                        .child(ag_diag_tile(
                            "本机时区与区域",
                            format!("{} · {}", env.info.tz_label, env.info.locale),
                            loc_sub.into(),
                            p.text_primary,
                            true,
                            p,
                        ))
                        .child(ag_diag_tile(
                            "目标出口环境",
                            format!(
                                "{} · {}",
                                env.expect_city.as_deref().unwrap_or("待识别"),
                                env.expect_tz.as_deref().unwrap_or("--")
                            ),
                            "按当前合规出口城市自动匹配".into(),
                            p.text_primary,
                            true,
                            p,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            switch_row_gated(
                                "env-check-sw",
                                "检测时区与区域偏差",
                                "出口核验后对比本机时区，跨区偏差时提醒",
                                env_check_on,
                                can_act,
                                p,
                                cx.listener(move |_, _, _, cx| {
                                    let next = !env_check_on;
                                    ctrl_ec.update(cx, |c, cx| {
                                        c.save_toggle_patch(
                                            "env-check-sw",
                                            next,
                                            move |x| x.env_check = next,
                                            "时区偏差检测已更新",
                                            cx,
                                        );
                                    });
                                }),
                            )
                            .border_b_1()
                            .border_color(rgb(p.card_border)),
                        )
                        .child(
                            switch_row_gated(
                                "env-tz-sw",
                                "同步 Windows 系统时区",
                                "对齐出口时调整系统时区；首次自动备份，撤防或退出无损还原",
                                env_align_tz_on,
                                can_act,
                                p,
                                cx.listener(move |_, _, _, cx| {
                                    let next = !env_align_tz_on;
                                    ctrl_tz.update(cx, |c, cx| {
                                        c.save_toggle_patch(
                                            "env-tz-sw",
                                            next,
                                            move |x| x.env_align_tz = next,
                                            "系统时区对齐选项已更新",
                                            cx,
                                        );
                                    });
                                }),
                            )
                            .border_b_1()
                            .border_color(rgb(p.card_border)),
                        )
                        .child(switch_row_gated(
                            "env-loc-sw",
                            "同步 Windows 默认位置",
                            "对齐出口时同步系统默认坐标，撤防或退出同样无损还原",
                            env_align_loc_on,
                            can_act,
                            p,
                            cx.listener(move |_, _, _, cx| {
                                let next = !env_align_loc_on;
                                ctrl_loc.update(cx, |c, cx| {
                                    c.save_toggle_patch(
                                        "env-loc-sw",
                                        next,
                                        move |x| x.env_align_location = next,
                                        "默认位置对齐选项已更新",
                                        cx,
                                    );
                                });
                            }),
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pt(px(9.))
                        .border_t_1()
                        .border_color(rgb(p.card_border))
                        .gap(px(10.))
                        .child(
                            mono_tabular(if let Some(ap) = env_applied.as_ref() {
                                format!(
                                    "已对齐 {}：{} → {} · 可随时还原",
                                    ap.city,
                                    if ap.tz_from.is_empty() {
                                        "原始"
                                    } else {
                                        &ap.tz_from
                                    },
                                    if ap.tz_to.is_empty() {
                                        "未改"
                                    } else {
                                        &ap.tz_to
                                    }
                                )
                            } else {
                                format!("原始时区：{} · 对齐前自动备份", env.info.tz_label)
                            })
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .text_size(px(11.))
                            .text_color(rgb(p.text_muted)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child({
                                    let can_rb =
                                        connected && !is_aligning_env && env_applied.is_some();
                                    action_button(
                                        "env-rollback-btn",
                                        "还原原始环境",
                                        ButtonKind::Secondary,
                                        can_rb,
                                        p,
                                    )
                                    .h(px(28.))
                                    .when(can_rb, |b| {
                                        b.on_mouse_up(
                                            MouseButton::Left,
                                            cx.listener(move |_, _, _, cx| {
                                                ctrl_rb.update(cx, |c, cx| {
                                                    c.send_request(
                                                        PipeRequest::RollbackEnvAlignment,
                                                        Some("已还原原始时区与默认位置"),
                                                        cx,
                                                    );
                                                });
                                            }),
                                        )
                                    })
                                })
                                .child({
                                    let can_align = connected && !is_aligning_env;
                                    let do_tz = env_align_tz_on || !env_align_loc_on;
                                    let do_loc = env_align_loc_on;
                                    action_button(
                                        "env-apply-align-btn",
                                        if is_aligning_env {
                                            "对齐中…"
                                        } else {
                                            "立即对齐出口"
                                        },
                                        ButtonKind::Primary,
                                        can_align,
                                        p,
                                    )
                                    .h(px(28.))
                                    .when(can_align, |b| {
                                        b.on_mouse_up(
                                            MouseButton::Left,
                                            cx.listener(move |_, _, _, cx| {
                                                ctrl_apply.update(cx, |c, cx| {
                                                    c.send_request(
                                                        PipeRequest::ApplyEnvAlignment {
                                                            align_tz: do_tz,
                                                            align_location: do_loc,
                                                        },
                                                        Some("已将本机环境对齐至当前出口"),
                                                        cx,
                                                    );
                                                });
                                            }),
                                        )
                                    })
                                }),
                        ),
                );

            let guide = page_guide_card(
                "时区与区域对齐说明",
                "仅调整本机环境 · 退出无损还原",
                &[
                    (
                        "1. 减少跨区风控",
                        "出口与本机系统时区不一致时，部分受管 AI 客户端会判定账号环境异常。",
                    ),
                    (
                        "2. 不改代理策略",
                        "仅通过只读探测识别出口地区并同步本机时区，不切换节点或改动分流规则。",
                    ),
                    (
                        "3. 自动备份复原",
                        "首次对齐前自动备份原始值；点「还原原始环境」、撤防或退出均自动恢复。",
                    ),
                ],
                p,
            );

            div()
                .flex()
                .flex_col()
                .w_full()
                .gap(px(10.))
                .child(div().w_full().flex().child(main_tz_card))
                .child(choreo.tile(1, 0).apply(guide))
        }
    };

    div()
        .flex()
        .flex_col()
        .w_full()
        .min_w(px(0.))
        .overflow_hidden()
        .gap(px(10.))
        .child(choreo.slot(0).apply(tabs))
        .child(offset_pane(subtab_dx, body))
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn render_bettbox_connector_page(
    ctrl: Entity<AppController>,
    cfg: &crate::protocol::Config,
    mihomo: &MihomoStatus,
    url_in: Entity<crate::widgets::text_input::DraftTextInput>,
    secret_in: Entity<crate::widgets::text_input::DraftTextInput>,
    clear_secret: bool,
    bb_dirty: bool,
    can_act: bool,
    is_saving: bool,
    is_saving_slot: bool,
    is_switching: bool,
    is_fixing_proc: bool,
    is_exporting: bool,
    choreo: PageChoreo,
    p: &'static ThemePalette,
    cx: &mut Context<ConsoleWindowView>,
) -> Div {
    let ctrl_r = ctrl.read(cx);
    let is_importing_slots = ctrl_r.is_scope_busy(&ActionScope::ImportBettboxSlots);
    let is_self_checking = ctrl_r.startup_self_check_running;
    let enabled = ctrl_r.effective_toggle("bb-enabled-sw", cfg.bettbox_enabled);
    let sync_port = ctrl_r.effective_toggle("bb-sync-port", cfg.bettbox_sync_port);
    let ensure_proc = ctrl_r.effective_toggle("bb-ensure-proc", cfg.bettbox_ensure_find_process);
    let auto_failover = ctrl_r.effective_toggle("bb-auto-failover", cfg.bettbox_auto_failover);
    let strict_landing =
        ctrl_r.effective_toggle("bb-strict-landing", cfg.bettbox_strict_landing_only);
    let keep_ag = ctrl_r.effective_toggle("bb-keep-ag", cfg.keep_antigravity_alive_on_trip);

    let slot_idx = ctrl_r.drafts.landing_slot_index.min(4);
    let slot_dirty = ctrl_r.landing_dirty;
    let slot_enabled = ctrl_r.drafts.landing_enabled;
    let slot_udp = ctrl_r.drafts.landing_udp;
    let slot_clear_pwd = ctrl_r.drafts.landing_clear_password;
    let slot_name_in = ctrl_r.inputs.landing_name.clone();
    let slot_server_in = ctrl_r.inputs.landing_server.clone();
    let slot_port_in = ctrl_r.inputs.landing_port.clone();
    let slot_user_in = ctrl_r.inputs.landing_username.clone();
    let slot_pwd_in = ctrl_r.inputs.landing_password.clone();

    let proc_off = mihomo.available && mihomo.find_process_mode.eq_ignore_ascii_case("off");
    let badge_tone = if !enabled {
        BadgeTone::Muted
    } else if mihomo.available && !proc_off {
        BadgeTone::Pass
    } else if mihomo.available && proc_off {
        BadgeTone::Warn
    } else {
        BadgeTone::Fail
    };
    let badge_label = if !enabled {
        "已关闭"
    } else if mihomo.available && !proc_off {
        "已接管"
    } else if proc_off {
        "待开启进程查找"
    } else {
        "未连接"
    };

    let endpoint_text = if mihomo.available && !mihomo.controller_url.is_empty() {
        mihomo.controller_url.clone()
    } else {
        "等待本机回环握手".into()
    };
    let endpoint_sub = if mihomo.available {
        format!(
            "{} · {}",
            if mihomo.core_name.is_empty() {
                "Mihomo"
            } else {
                mihomo.core_name.as_str()
            },
            if mihomo.source_kind.is_empty() {
                "自动发现"
            } else {
                mihomo.source_kind.as_str()
            }
        )
    } else {
        mihomo.note.clone()
    };

    let port_text = match mihomo.mixed_port {
        Some(mp) => format!(
            "端口 {mp}{}",
            if mihomo.tun_enabled {
                " · TUN 已开"
            } else {
                ""
            }
        ),
        None if mihomo.tun_enabled => "TUN 虚拟网卡".into(),
        None => format!("守护端口 {}", cfg.proxy_port),
    };
    let proc_mode_text = if !mihomo.available {
        "待检测".into()
    } else if mihomo.find_process_mode.is_empty() {
        "默认".into()
    } else if proc_off {
        "关闭查找 (off)".into()
    } else {
        format!("已开启 ({})", mihomo.find_process_mode)
    };

    let ctrl_en = ctrl.clone();
    let ctrl_fix = ctrl.clone();
    let ctrl_exp = ctrl.clone();

    let hero_card = bento_card_bloom(p, 17., 14., choreo.tile(0, 0))
        .w_full()
        .gap(px(10.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.text_primary))
                                .child("Bettbox 外部控制连接器"),
                        )
                        .child(status_pill(badge_label, badge_tone, p))
                        .child(tone_tag(
                            if is_self_checking {
                                "环境自检中…".into()
                            } else {
                                format!("心跳每 {}s", cfg.clamped_interval_secs())
                            },
                            if is_self_checking {
                                BadgeTone::Warn
                            } else {
                                BadgeTone::Pass
                            },
                            p,
                        ))
                        .when(mihomo.has_custom_secret, |r| {
                            r.child(tone_tag("DPAPI 密钥已存", BadgeTone::Pass, p))
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            spinning_action_button(
                                "bb-self-check-btn",
                                "icons/ui/refresh.svg",
                                if is_self_checking {
                                    "自检中…"
                                } else {
                                    "环境自检"
                                },
                                ButtonKind::Secondary,
                                can_act && !is_self_checking,
                                is_self_checking,
                                p,
                            )
                            .h(px(27.))
                            .px(px(9.5))
                            .text_size(px(11.))
                            .when(can_act && !is_self_checking, |b| {
                                let ctrl_chk = ctrl.clone();
                                b.on_mouse_up(
                                    MouseButton::Left,
                                    cx.listener(move |_, _, _, cx| {
                                        ctrl_chk.update(cx, |c, cx| {
                                            c.run_startup_network_self_check(cx);
                                        });
                                    }),
                                )
                            }),
                        )
                        .when(proc_off, |row| {
                            row.child(
                                spinning_action_button(
                                    "bb-fix-proc-btn",
                                    "icons/ui/refresh.svg",
                                    if is_fixing_proc {
                                        "开启中…"
                                    } else {
                                        "一键开启进程查找"
                                    },
                                    ButtonKind::Primary,
                                    can_act && !is_fixing_proc,
                                    is_fixing_proc,
                                    p,
                                )
                                .h(px(27.))
                                .px(px(10.))
                                .text_size(px(11.))
                                .when(
                                    can_act && !is_fixing_proc,
                                    |b| {
                                        b.on_mouse_up(
                                            MouseButton::Left,
                                            cx.listener(move |_, _, _, cx| {
                                                ctrl_fix.update(cx, |c, cx| {
                                                    c.send_request(
                                                        PipeRequest::FixBettboxProcessMode,
                                                        Some("已将 Bettbox 进程查找开启为 strict"),
                                                        cx,
                                                    );
                                                });
                                            }),
                                        )
                                    },
                                ),
                            )
                        })
                        .child(
                            spinning_action_button(
                                "bb-export-js-btn",
                                "icons/ui/download.svg",
                                if is_exporting {
                                    "生成中…"
                                } else if mihomo.script_sync_needed {
                                    "● 生成 AI 覆写脚本（待同步）"
                                } else {
                                    "生成 AI 覆写脚本"
                                },
                                if mihomo.script_sync_needed {
                                    ButtonKind::Primary
                                } else {
                                    ButtonKind::Secondary
                                },
                                can_act && !is_exporting,
                                is_exporting,
                                p,
                            )
                            .h(px(27.))
                            .px(px(10.))
                            .text_size(px(11.))
                            .when(can_act && !is_exporting, |b| {
                                b.on_mouse_up(
                                    MouseButton::Left,
                                    cx.listener(move |_, _, _, cx| {
                                        ctrl_exp.update(cx, |c, cx| {
                                            c.send_request(
                                                PipeRequest::ExportBettboxOverrideScript,
                                                None,
                                                cx,
                                            );
                                        });
                                    }),
                                )
                            }),
                        )
                        .child(toggle_switch("bb-enabled-sw", enabled, can_act, p).when(
                            can_act,
                            |sw| {
                                sw.on_mouse_up(
                                    MouseButton::Left,
                                    cx.listener(move |_, _, _, cx| {
                                        let next = !enabled;
                                        ctrl_en.update(cx, |c, cx| {
                                            c.save_toggle_patch(
                                                "bb-enabled-sw",
                                                next,
                                                move |x| x.bettbox_enabled = next,
                                                if next {
                                                    "已开启 Bettbox 连接器联动"
                                                } else {
                                                    "已暂停 Bettbox 连接器联动"
                                                },
                                                cx,
                                            );
                                        });
                                    }),
                                )
                            },
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(9.))
                .child(ag_diag_tile(
                    "外部控制接口",
                    endpoint_text,
                    endpoint_sub,
                    if mihomo.available {
                        p.text_primary
                    } else {
                        p.badge_warn.text
                    },
                    true,
                    p,
                ))
                .child(ag_diag_tile(
                    "代理端口与模式",
                    port_text,
                    if sync_port {
                        "已开启混合端口自动跟随".into()
                    } else {
                        "固定使用手动代理端口".into()
                    },
                    p.text_primary,
                    true,
                    p,
                ))
                .child(ag_diag_tile(
                    "查找进程 (Process)",
                    proc_mode_text,
                    if proc_off {
                        "关闭时进程分流与子进程审计不生效".into()
                    } else {
                        "可识别 Antigravity 及 MCP 子进程".into()
                    },
                    if proc_off {
                        p.badge_fail.text
                    } else {
                        p.text_primary
                    },
                    false,
                    p,
                ))
                .child(ag_diag_tile(
                    "两级自愈与防漏",
                    format!(
                        "中转 {} · 落地 {} · 秒断 {}",
                        mihomo.relay_failovers,
                        mihomo.landing_failovers,
                        mihomo.direct_leaks_closed
                    ),
                    if strict_landing {
                        "已严守静态落地底线（绝不降级普通机场）".into()
                    } else {
                        "允许无可用落地时回退合规机场节点".into()
                    },
                    p.text_primary,
                    true,
                    p,
                )),
        );

    // 链式落地实时拨号拓扑卡片（按真实流量方向展示：本机 -> 前置机场中转 -> 静态落地 -> 目标策略组）
    let chain_card = mihomo.active_chain.as_ref().map(|chain| {
        let relay_delay_txt = chain
            .relay_delay_ms
            .map(|d| format!("{d}ms"))
            .unwrap_or_else(|| "待测".into());
        let mut relay_grid = div().flex().flex_wrap().gap(px(6.));
        for cand in chain.relay_candidates.iter().take(12) {
            let r_name = cand.name.clone();
            let is_cur_relay = r_name == chain.relay_node;
            let r_delay = cand
                .delay_ms
                .map(|d| format!("{d}ms"))
                .unwrap_or_else(|| "--".into());
            let sel_grp = chain.relay_selector_group.clone();
            let ctrl_relay = ctrl.clone();
            relay_grid = relay_grid.child(
                action_button(
                    SharedString::from(format!("bb-relay-{r_name}")),
                    format!("{r_name} · {r_delay}"),
                    if is_cur_relay {
                        ButtonKind::Primary
                    } else {
                        ButtonKind::Secondary
                    },
                    can_act && !is_switching,
                    p,
                )
                .h(px(25.))
                .px(px(8.5))
                .text_size(px(10.5))
                .when(can_act && !is_switching && !is_cur_relay, |b| {
                    b.on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |_, _, _, cx| {
                            let g = sel_grp.clone();
                            let n = r_name.clone();
                            ctrl_relay.update(cx, |c, cx| {
                                c.send_request_msg(
                                    PipeRequest::SwitchProxyNode {
                                        group: g.clone(),
                                        node: n.clone(),
                                        close_connections: true,
                                    },
                                    Some(format!(
                                        "已切换前置中转 [{g}] -> 「{n}」（静态落地 IP 保持不变）"
                                    )),
                                    cx,
                                );
                            });
                        }),
                    )
                }),
            );
        }

        bento_card_bloom(p, 17., 13., choreo.tile(1, 1))
            .w_full()
            .gap(px(9.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.text_primary))
                                    .child(format!("实时链式拨号拓扑 · 槽位 {}", chain.slot)),
                            )
                            .child(tone_tag("换中转保静态 IP", BadgeTone::Pass, p)),
                    )
                    .child(
                        mono_tabular(format!(
                            "本机 → {} ({relay_delay_txt}) → {} (静态落地) → {}",
                            chain.relay_node, chain.landing_node, mihomo.active_group
                        ))
                        .text_size(px(11.))
                        .text_color(rgb(p.text_secondary)),
                    ),
            )
            .when(!chain.relay_candidates.is_empty(), |card| {
                card.child(
                    div()
                        .text_size(px(10.5))
                        .text_color(rgb(p.text_muted))
                        .child(format!(
                            "前置中转快捷切流（操作 {}，不改变最终静态住宅 IP）：",
                            chain.relay_selector_group
                        )),
                )
                .child(relay_grid)
            })
    });

    // 5 槽位链式落地节点（A~E）可视化配置卡片（无需手动编辑 JS）
    let slot_codes = ["A", "B", "C", "D", "E"];
    let active_slot_code = slot_codes[slot_idx];
    let cur_slot_pub = mihomo.landing_slots.get(slot_idx);
    let cur_has_pwd = cur_slot_pub.is_some_and(|s| s.has_password);
    let configured_count = mihomo
        .landing_slots
        .iter()
        .filter(|s| s.is_active_configured())
        .count();

    let mut slot_tabs = div().flex().items_center().gap(px(6.));
    for (i, code) in slot_codes.iter().enumerate() {
        let sp = mihomo.landing_slots.get(i);
        let is_active_cfg = sp.is_some_and(|s| s.is_active_configured());
        let is_selected = i == slot_idx;
        let tab_label = match sp {
            Some(s) if is_active_cfg => format!("● 槽位 {code} · {}", s.name),
            _ => format!("槽位 {code}"),
        };
        let ctrl_pick = ctrl.clone();
        slot_tabs = slot_tabs.child(
            action_button(
                SharedString::from(format!("bb-slot-tab-{code}")),
                tab_label,
                if is_selected {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Secondary
                },
                true,
                p,
            )
            .h(px(26.))
            .px(px(9.))
            .text_size(px(11.))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |_, _, _, cx| {
                    ctrl_pick.update(cx, |c, cx| c.select_landing_slot(i, cx));
                }),
            ),
        );
    }

    let ctrl_sl_en = ctrl.clone();
    let ctrl_sl_udp = ctrl.clone();
    let ctrl_sl_clr = ctrl.clone();
    let ctrl_sl_rst = ctrl.clone();
    let ctrl_sl_save = ctrl.clone();
    let ctrl_sl_exp = ctrl.clone();

    let landing_slots_card = bento_card_bloom(p, 17., 14., choreo.tile(1, 0))
        .w_full()
        .gap(px(10.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.text_primary))
                                .child("链式落地节点配置（5 槽位可视化 · 告别手改 JS）"),
                        )
                        .child(tone_tag(
                            if configured_count > 0 {
                                format!("已启用 {configured_count}/5")
                            } else {
                                "待填写落地".into()
                            },
                            if configured_count > 0 {
                                BadgeTone::Pass
                            } else {
                                BadgeTone::Warn
                            },
                            p,
                        ))
                        .when(slot_dirty, |r| r.child(tone_tag("未保存", BadgeTone::Warn, p))),
                )
                .child(
                    mono_tabular(format!("独占中转池：链式落地{active_slot_code}"))
                        .text_size(px(10.5))
                        .text_color(rgb(p.text_muted)),
                ),
        )
        .child(slot_tabs)
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(9.))
                .child(div().w(gpui::relative(0.30)).child(labeled_field(
                    "落地节点展示名称",
                    slot_name_in,
                    p,
                )))
                .child(div().flex_1().child(labeled_field(
                    "落地服务器 IP / 域名",
                    slot_server_in,
                    p,
                )))
                .child(div().w(px(130.)).child(labeled_field(
                    "SOCKS5 端口",
                    slot_port_in,
                    p,
                ))),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(9.))
                .child(div().flex_1().child(labeled_field(
                    "用户名 (Username)",
                    slot_user_in,
                    p,
                )))
                .child(div().flex_1().child(labeled_field(
                    if cur_has_pwd {
                        "密码（已 DPAPI 加密保存，留空保留原密码）"
                    } else {
                        "密码 (Password · DPAPI 本机加密)"
                    },
                    slot_pwd_in,
                    p,
                ))),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(16.))
                .child(div().flex_1().child(switch_row_gated(
                    "bb-slot-enabled-sw",
                    "启用此落地槽位",
                    "未启用的槽位不会生成进 Bettbox 策略组",
                    slot_enabled,
                    can_act,
                    p,
                    cx.listener(move |_, _, _, cx| {
                        ctrl_sl_en.update(cx, |c, cx| {
                            c.drafts.landing_enabled = !c.drafts.landing_enabled;
                            c.landing_dirty = true;
                            cx.notify();
                        });
                    }),
                )))
                .child(div().flex_1().child(switch_row_gated(
                    "bb-slot-udp-sw",
                    "承载 UDP 流量 (udp: true)",
                    "关闭后该条落地仅转发 TCP 连接",
                    slot_udp,
                    can_act,
                    p,
                    cx.listener(move |_, _, _, cx| {
                        ctrl_sl_udp.update(cx, |c, cx| {
                            c.drafts.landing_udp = !c.drafts.landing_udp;
                            c.landing_dirty = true;
                            cx.notify();
                        });
                    }),
                )))
                .child(div().flex_1().child(switch_row_gated(
                    "bb-slot-clr-pwd-sw",
                    "保存时清除已存密码",
                    "切换为无密 SOCKS5 落地时开启",
                    slot_clear_pwd,
                    can_act,
                    p,
                    cx.listener(move |_, _, _, cx| {
                        ctrl_sl_clr.update(cx, |c, cx| {
                            c.drafts.landing_clear_password = !c.drafts.landing_clear_password;
                            c.landing_dirty = true;
                            cx.notify();
                        });
                    }),
                ))),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .pt(px(8.))
                .border_t_1()
                .border_color(rgb(p.card_border))
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(rgb(p.text_muted))
                        .child(if configured_count == 0 {
                            "若 Bettbox 已有 5 槽位脚本可点「从 Bettbox 读取」；新用户填完后点「生成并同步 Bettbox 脚本」"
                        } else {
                            "保存修改后点「生成并同步 Bettbox 脚本」导出覆写；在 Bettbox 改过脚本可点「从 Bettbox 读取」同步"
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .child(
                            spinning_action_button(
                                "bb-slot-import-btn",
                                "icons/ui/refresh.svg",
                                if is_importing_slots {
                                    "读取中…"
                                } else {
                                    "从 Bettbox 读取"
                                },
                                ButtonKind::Secondary,
                                can_act && !is_importing_slots,
                                is_importing_slots,
                                p,
                            )
                            .h(px(27.))
                            .px(px(10.))
                            .text_size(px(11.))
                            .when(can_act && !is_importing_slots, |b| {
                                let ctrl_imp = ctrl.clone();
                                b.on_mouse_up(
                                    MouseButton::Left,
                                    cx.listener(move |_, _, _, cx| {
                                        ctrl_imp.update(cx, |c, cx| {
                                            c.import_bettbox_landing_slots(cx);
                                        });
                                    }),
                                )
                            }),
                        )
                        .when(slot_dirty, |row| {
                            row.child(
                                action_button(
                                    "bb-slot-reset-btn",
                                    "撤销",
                                    ButtonKind::Secondary,
                                    can_act,
                                    p,
                                )
                                .h(px(27.))
                                .px(px(10.))
                                .text_size(px(11.))
                                .when(can_act, |b| {
                                    b.on_mouse_up(
                                        MouseButton::Left,
                                        cx.listener(move |_, _, _, cx| {
                                            ctrl_sl_rst
                                                .update(cx, |c, cx| c.reset_landing_slot_drafts(cx));
                                        }),
                                    )
                                }),
                            )
                        })
                        .child(
                            spinning_action_button(
                                "bb-slot-save-btn",
                                "icons/ui/refresh.svg",
                                if is_saving_slot {
                                    "保存中…".to_string()
                                } else {
                                    format!("保存槽位 {active_slot_code}")
                                },
                                if mihomo.script_sync_needed && !slot_dirty {
                                    ButtonKind::Secondary
                                } else {
                                    ButtonKind::Primary
                                },
                                can_act && !is_saving_slot,
                                is_saving_slot,
                                p,
                            )
                            .h(px(27.))
                            .px(px(11.))
                            .text_size(px(11.))
                            .when(can_act && !is_saving_slot, |b| {
                                b.on_mouse_up(
                                    MouseButton::Left,
                                    cx.listener(move |_, _, _, cx| {
                                        ctrl_sl_save.update(cx, |c, cx| {
                                            c.save_landing_slot_from_drafts(cx);
                                        });
                                    }),
                                )
                            }),
                        )
                        .child(
                            spinning_action_button(
                                "bb-slot-export-btn",
                                "icons/ui/download.svg",
                                if is_exporting {
                                    "同步中…"
                                } else if mihomo.script_sync_needed {
                                    "● 生成并同步 Bettbox 脚本"
                                } else {
                                    "生成并同步 Bettbox 脚本"
                                },
                                if mihomo.script_sync_needed {
                                    ButtonKind::Primary
                                } else {
                                    ButtonKind::Secondary
                                },
                                can_act && !is_exporting,
                                is_exporting,
                                p,
                            )
                            .h(px(27.))
                            .px(px(11.))
                            .text_size(px(11.))
                            .when(can_act && !is_exporting, |b| {
                                b.on_mouse_up(
                                    MouseButton::Left,
                                    cx.listener(move |_, _, _, cx| {
                                        ctrl_sl_exp.update(cx, |c, cx| {
                                            c.send_request(
                                                PipeRequest::ExportBettboxOverrideScript,
                                                None,
                                                cx,
                                            );
                                        });
                                    }),
                                )
                            }),
                        ),
                ),
        )
        .when(mihomo.script_sync_needed, |card| {
            let sync_reason = if mihomo.script_sync_reason.trim().is_empty() {
                "检测到新版防直连规则模板或落地槽位变更，请点击上方高亮的「● 生成并同步 Bettbox 脚本」完成同步。"
                    .to_string()
            } else {
                mihomo.script_sync_reason.clone()
            };
            card.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.5))
                    .px(px(11.))
                    .py(px(8.))
                    .rounded(px(9.5))
                    .bg(rgba(p.badge_warn.bg))
                    .border_1()
                    .border_color(rgba(p.hero_disarmed.border))
                    .child(pulse_status_dot(
                        "bb-slot-sync-banner-dot",
                        p.badge_warn.dot,
                        6.5,
                        true,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_size(px(11.5))
                            .line_height(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(p.badge_warn.text))
                            .child(sync_reason),
                    ),
            )
        });

    // 策略组与候选节点快捷切流卡片
    let nodes_card = if mihomo.available && !mihomo.candidates.is_empty() {
        let mut group_pills = div().flex().flex_wrap().items_center().gap(px(6.));
        for grp in mihomo.groups.iter().take(12) {
            let grp_name = grp.clone();
            let is_active_grp = grp == &mihomo.active_group;
            let ctrl_grp = ctrl.clone();
            group_pills = group_pills.child(
                action_button(
                    SharedString::from(format!("bb-grp-{grp_name}")),
                    grp_name.clone(),
                    if is_active_grp {
                        ButtonKind::Primary
                    } else {
                        ButtonKind::Ghost
                    },
                    can_act,
                    p,
                )
                .h(px(24.))
                .px(px(8.))
                .text_size(px(10.5))
                .when(can_act && !is_active_grp, |b| {
                    b.on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |_, _, _, cx| {
                            let target_grp = grp_name.clone();
                            ctrl_grp.update(cx, |c, cx| {
                                c.save_config_patch(
                                    move |x| x.bettbox_preferred_group = target_grp.clone(),
                                    "已切换绑定的 Bettbox 策略组",
                                    cx,
                                );
                            });
                        }),
                    )
                }),
            );
        }

        let mut node_grid = div().flex().flex_wrap().gap(px(7.));
        for cand in mihomo.candidates.iter().take(16) {
            let node_name = cand.name.clone();
            let is_cur = node_name == mihomo.active_node;
            let delay_str = cand
                .delay_ms
                .map(|d| format!("{d}ms"))
                .unwrap_or_else(|| "--".into());
            let label = format!("{node_name} · {delay_str}");
            let active_grp = mihomo.active_group.clone();
            let ctrl_sw = ctrl.clone();
            node_grid = node_grid.child(
                action_button(
                    SharedString::from(format!("bb-node-{node_name}")),
                    label,
                    if is_cur {
                        ButtonKind::Primary
                    } else {
                        ButtonKind::Secondary
                    },
                    can_act && !is_switching,
                    p,
                )
                .h(px(26.))
                .px(px(9.))
                .text_size(px(11.))
                .when(can_act && !is_switching && !is_cur, |b| {
                    b.on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |_, _, _, cx| {
                            let g = active_grp.clone();
                            let n = node_name.clone();
                            ctrl_sw.update(cx, |c, cx| {
                                c.send_request_msg(
                                    PipeRequest::SwitchProxyNode {
                                        group: g.clone(),
                                        node: n.clone(),
                                        close_connections: true,
                                    },
                                    Some(format!("已切换 [{g}] 至「{n}」并触发安全复检")),
                                    cx,
                                );
                            });
                        }),
                    )
                }),
            );
        }

        Some(
            bento_card_bloom(p, 17., 13., choreo.tile(2, 0))
                .w_full()
                .gap(px(9.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.text_primary))
                                .child(format!("当前策略组 [{}] · 快捷切流", mihomo.active_group)),
                        )
                        .child(group_pills),
                )
                .child(node_grid),
        )
    } else {
        None
    };

    // 外部控制地址与控制密码表单卡片（置顶紧随总览卡片，方便首次接入时立即填写密码）
    let ctrl_clr = ctrl.clone();
    let ctrl_rst = ctrl.clone();
    let ctrl_save = ctrl.clone();
    let cred_card = bento_card_bloom(p, 17., 13., choreo.tile(0, 1))
        .w_full()
        .gap(px(9.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.text_primary))
                                .child("外部控制端口与控制密码"),
                        )
                        .when(bb_dirty, |r| {
                            r.child(tone_tag("未保存", BadgeTone::Warn, p))
                        }),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(rgb(p.text_muted))
                        .child("对应 Bettbox「设置 -> 常规 -> 外部控制 / 控制密码」"),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(10.))
                .child(div().flex_1().child(labeled_field(
                    "外部控制端口 / 地址（留空自动发现）",
                    url_in,
                    p,
                )))
                .child(div().flex_1().child(labeled_field(
                    "控制密码 Secret（DPAPI 本机加密）",
                    secret_in,
                    p,
                ))),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .pt(px(6.))
                .border_t_1()
                .border_color(rgb(p.card_border))
                .child(div().flex_1().child(switch_row_gated(
                    "bb-clr-sec",
                    "保存时清除已保存的控制密码",
                    "当 Bettbox 清空了控制密码时勾选",
                    clear_secret,
                    can_act,
                    p,
                    cx.listener(move |_, _, _, cx| {
                        ctrl_clr.update(cx, |c, cx| {
                            c.drafts.bettbox_clear_secret = !c.drafts.bettbox_clear_secret;
                            c.bettbox_dirty = true;
                            cx.notify();
                        });
                    }),
                )))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .when(bb_dirty, |row| {
                            row.child(
                                action_button(
                                    "bb-reset-btn",
                                    "撤销",
                                    ButtonKind::Secondary,
                                    can_act,
                                    p,
                                )
                                .h(px(27.))
                                .px(px(10.))
                                .text_size(px(11.))
                                .when(can_act, |b| {
                                    b.on_mouse_up(
                                        MouseButton::Left,
                                        cx.listener(move |_, _, _, cx| {
                                            ctrl_rst.update(cx, |c, cx| c.reset_bettbox_drafts(cx));
                                        }),
                                    )
                                }),
                            )
                        })
                        .child(
                            spinning_action_button(
                                "bb-save-btn",
                                "icons/ui/refresh.svg",
                                if is_saving {
                                    "加密保存中…"
                                } else {
                                    "保存连接器配置"
                                },
                                ButtonKind::Primary,
                                can_act && !is_saving,
                                is_saving,
                                p,
                            )
                            .h(px(27.))
                            .px(px(12.))
                            .text_size(px(11.))
                            .when(can_act && !is_saving, |b| {
                                b.on_mouse_up(
                                    MouseButton::Left,
                                    cx.listener(move |_, _, _, cx| {
                                        ctrl_save
                                            .update(cx, |c, cx| c.save_bettbox_from_drafts(cx));
                                    }),
                                )
                            }),
                        ),
                ),
        );

    // 自动化守护开关卡片（全宽两列栅格排布，减少纵向滚动）
    let ctrl_s1 = ctrl.clone();
    let ctrl_s2 = ctrl.clone();
    let ctrl_s3 = ctrl.clone();
    let ctrl_s_strict = ctrl.clone();
    let ctrl_s4 = ctrl.clone();
    let switches_card = bento_card_bloom(p, 17., 13., choreo.tile(2, 1))
        .w_full()
        .gap(px(8.))
        .child(
            div()
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.text_primary))
                .pb(px(2.))
                .child("自动化自愈与防误杀策略"),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .w_full()
                .gap(px(18.))
                .child(div().flex_1().child(switch_row_gated(
                    "bb-sync-port",
                    "自动跟随 Bettbox 混合端口",
                    "Bettbox 端口变更时自动更新探测通道",
                    sync_port,
                    can_act,
                    p,
                    cx.listener(move |_, _, _, cx| {
                        let next = !sync_port;
                        ctrl_s1.update(cx, |c, cx| {
                            c.save_toggle_patch(
                                "bb-sync-port",
                                next,
                                move |x| x.bettbox_sync_port = next,
                                "端口自动同步策略已更新",
                                cx,
                            );
                        });
                    }),
                )))
                .child(div().flex_1().child(switch_row_gated(
                    "bb-ensure-proc",
                    "自动修复 Bettbox 进程查找",
                    "检测到关闭查找 (off) 时自动开启 strict",
                    ensure_proc,
                    can_act,
                    p,
                    cx.listener(move |_, _, _, cx| {
                        let next = !ensure_proc;
                        ctrl_s2.update(cx, |c, cx| {
                            c.save_toggle_patch(
                                "bb-ensure-proc",
                                next,
                                move |x| x.bettbox_ensure_find_process = next,
                                "进程查找自检修复策略已更新",
                                cx,
                            );
                        });
                    }),
                ))),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .w_full()
                .gap(px(18.))
                .child(div().flex_1().child(switch_row_gated(
                    "bb-auto-failover",
                    "链式两级自动故障自愈",
                    "一级换前置中转保静态 IP，二级切备用静态落地",
                    auto_failover,
                    can_act,
                    p,
                    cx.listener(move |_, _, _, cx| {
                        let next = !auto_failover;
                        ctrl_s3.update(cx, |c, cx| {
                            c.save_toggle_patch(
                                "bb-auto-failover",
                                next,
                                move |x| x.bettbox_auto_failover = next,
                                "Bettbox 两级自动切流自愈已更新",
                                cx,
                            );
                        });
                    }),
                )))
                .child(div().flex_1().child(switch_row_gated(
                    "bb-strict-landing",
                    "严守静态落地底线（防降级）",
                    "全部静态落地失效时保持防火墙隔离，绝不回退普通机场节点",
                    strict_landing,
                    can_act,
                    p,
                    cx.listener(move |_, _, _, cx| {
                        let next = !strict_landing;
                        ctrl_s_strict.update(cx, |c, cx| {
                            c.save_toggle_patch(
                                "bb-strict-landing",
                                next,
                                move |x| x.bettbox_strict_landing_only = next,
                                if next {
                                    "已开启严守静态落地底线（绝不降级普通机场）"
                                } else {
                                    "已允许所有落地失效时回退合规机场节点"
                                },
                                cx,
                            );
                        });
                    }),
                ))),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .w_full()
                .gap(px(18.))
                .child(div().flex_1().child(switch_row_gated(
                    "bb-keep-ag",
                    "Antigravity 熔断免强杀保护",
                    "仅用系统防火墙断网冻结，保住编码与终端会话",
                    keep_ag,
                    can_act,
                    p,
                    cx.listener(move |_, _, _, cx| {
                        let next = !keep_ag;
                        ctrl_s4.update(cx, |c, cx| {
                            c.save_toggle_patch(
                                "bb-keep-ag",
                                next,
                                move |x| x.keep_antigravity_alive_on_trip = next,
                                "反重力免强杀保护策略已更新",
                                cx,
                            );
                        });
                    }),
                )))
                .child(div().flex_1()),
        );

    let mut page = div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(10.))
        .child(hero_card)
        .child(cred_card)
        .child(landing_slots_card);
    if let Some(cc) = chain_card {
        page = page.child(cc);
    }
    if let Some(nc) = nodes_card {
        page = page.child(nc);
    }
    page.child(switches_card)
}

struct AgCardCtx<'a> {
    ag: &'a AntigravityProxyStatus,
    updates: &'a UpdateSummary,
    guard_proxy_port: u16,
    require_ag_proxy: bool,
    privacy_mask: bool,
    connected: bool,
    tripped: bool,
    can_act: bool,
    is_rechecking: bool,
    is_repairing: bool,
}

fn render_antigravity_proxy_card(
    ctrl: Entity<AppController>,
    ctx: AgCardCtx<'_>,
    choreo: PageChoreo,
    p: &'static ThemePalette,
    cx: &mut Context<ConsoleWindowView>,
) -> Div {
    let AgCardCtx {
        ag,
        updates,
        guard_proxy_port,
        require_ag_proxy,
        privacy_mask,
        connected,
        tripped,
        can_act,
        is_rechecking,
        is_repairing,
    } = ctx;
    let can_repair = connected && !tripped && ag.installed && !is_repairing;
    let vm = project_antigravity_proxy_card(ag, guard_proxy_port, privacy_mask, now_unix_secs());
    let show_degraded_alert = vm.is_degraded && require_ag_proxy;
    let (pill_label, pill_tone) = if !require_ag_proxy && ag.installed && !ag.is_ready_for_launch()
    {
        ("已关闭核验".to_string(), BadgeTone::Muted)
    } else {
        (vm.pill_label, vm.pill_tone)
    };
    let display_dir = if privacy_mask {
        mask_windows_user_path(&vm.dir_text)
    } else {
        vm.dir_text.clone()
    };
    let ctrl_toggle = ctrl.clone();
    let ctrl_to_updates = ctrl.clone();
    let ctrl_repair = ctrl.clone();
    let ctrl_recheck = ctrl;

    let has_ag_update = updates.antigravity_proxy.phase == UpdateCheckPhase::UpdateAvailable;
    let ag_update_tag = updates
        .antigravity_proxy
        .latest_version
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(|v| format!("v{}", v.trim_start_matches(['v', 'V'])))
        .unwrap_or_else(|| "新版".into());
    let ag_upd_surf = p.badge(BadgeTone::Warn);

    let ver_color = if vm.version_warn {
        p.badge_warn.text
    } else if ag.installed {
        p.text_primary
    } else {
        p.text_muted
    };
    let dll_color = if !require_ag_proxy && vm.dll_tone == BadgeTone::Fail {
        p.text_muted
    } else {
        match vm.dll_tone {
            BadgeTone::Pass => p.badge_pass.text,
            BadgeTone::Fail => p.badge_fail.text,
            BadgeTone::Warn => p.badge_warn.text,
            BadgeTone::Muted => p.text_muted,
        }
    };
    let cfg_color = match vm.config_tone {
        BadgeTone::Pass => p.text_primary,
        BadgeTone::Fail => p.badge_fail.text,
        BadgeTone::Warn => p.badge_warn.text,
        BadgeTone::Muted => p.text_muted,
    };
    let rt_color = if !require_ag_proxy && vm.runtime_tone == BadgeTone::Fail {
        p.text_secondary
    } else {
        match vm.runtime_tone {
            BadgeTone::Pass => p.badge_pass.text,
            BadgeTone::Fail => p.badge_fail.text,
            BadgeTone::Warn => p.badge_warn.text,
            BadgeTone::Muted => p.text_secondary,
        }
    };

    let guide_box = page_guide_card(
        "代理注入原理",
        "组件：yuaotian/antigravity-proxy",
        &[
            (
                "1. 强制接管流量",
                "Antigravity 部分后台组件不走系统代理，注入后强制全部经本地代理转发。",
            ),
            (
                "2. 更新覆盖风险",
                "客户端自动更新可能覆盖 version.dll 导致注入失效，系统会及时告警。",
            ),
            (
                "3. 修复或静音告警",
                "改用启动器或 TUN 时可关闭下方门禁；如需 DLL 注入，点「下载并热修复」补回。",
            ),
        ],
        p,
    );

    let recheck_hover_bg = p.sidebar_hover_bg;

    let ag_card = bento_card_bloom(p, 17., 14., choreo.tile(0, 0))
        .flex_1()
        .gap(px(10.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(9.))
                        .child(brand_icon_scaled(
                            "antigravity",
                            24.0,
                            6.0,
                            p.is_dark,
                            choreo.icon_scale(1, 0),
                        ))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.text_primary))
                                        .child("反重力代理注入"),
                                )
                                .child(
                                    mono_tabular(format!(
                                        "antigravity-proxy · {}",
                                        vm.checked_age_label
                                            .as_deref()
                                            .map(|a| format!("核验于 {a}"))
                                            .unwrap_or_else(|| "实时核验".into())
                                    ))
                                    .text_size(px(11.))
                                    .text_color(rgb(p.text_muted)),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .when(has_ag_update, |row| {
                            row.child(
                                div()
                                    .id("env-ag-upd-pill")
                                    .flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .h(px(24.))
                                    .px(px(9.))
                                    .rounded(px(999.))
                                    .bg(rgba(ag_upd_surf.bg))
                                    .border_1()
                                    .border_color(rgb(ag_upd_surf.dot))
                                    .cursor_pointer()
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(ag_upd_surf.text))
                                    .child(status_dot(ag_upd_surf.dot, 5.0))
                                    .child(format!("可更新 {ag_update_tag} →"))
                                    .on_mouse_up(
                                        MouseButton::Left,
                                        cx.listener(move |_, _, _, cx| {
                                            ctrl_to_updates.update(cx, |c, cx| {
                                                c.set_nav(NavSection::Updates, cx);
                                            });
                                        }),
                                    ),
                            )
                        })
                        .child(status_pill(pill_label, pill_tone, p)),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(9.))
                .child(choreo.inner_bloom(1, 0).apply(ag_diag_tile(
                    "客户端版本",
                    vm.version_primary,
                    vm.version_sub,
                    ver_color,
                    true,
                    p,
                )))
                .child(choreo.inner_bloom(1, 1).apply(ag_diag_tile(
                    "注入模块 (version.dll)",
                    vm.dll_primary,
                    vm.dll_sub,
                    dll_color,
                    false,
                    p,
                ))),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(9.))
                .child(choreo.inner_bloom(1, 2).apply(ag_diag_tile(
                    "代理配置 (config.json)",
                    vm.config_primary,
                    vm.config_sub,
                    cfg_color,
                    true,
                    p,
                )))
                .child(choreo.inner_bloom(1, 3).apply(ag_diag_tile(
                    "运行态注入 (language_server)",
                    vm.runtime_primary,
                    vm.runtime_sub,
                    rt_color,
                    false,
                    p,
                ))),
        )
        .child({
            let mut bar = inset_box(p).px(px(12.)).py(px(8.)).gap(px(2.5));
            if show_degraded_alert {
                bar = bar
                    .bg(rgba(p.badge_fail.bg))
                    .border_color(rgba(p.hero_tripped.border));
            }
            let summary_line = if show_degraded_alert {
                format!("! {}", vm.summary_text)
            } else if vm.is_degraded && !require_ag_proxy {
                "已关闭注入核验（适用启动器、全局 TUN 或自定义代理）；如需 DLL 注入可点右下角热修复。".to_string()
            } else {
                vm.summary_text
            };
            bar.child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(if show_degraded_alert {
                        p.badge_fail.text
                    } else if ag.installed {
                        p.text_primary
                    } else {
                        p.text_muted
                    }))
                    .child(summary_line),
            )
            .child(
                mono_tabular(format!("安装目录：{display_dir}"))
                    .truncate()
                    .text_size(px(10.5))
                    .text_color(rgb(p.text_muted)),
            )
        })
        .child(choreo.inner_bloom(1, 4).apply(guide_box))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .pt(px(10.))
                .border_t_1()
                .border_color(rgb(p.card_border))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .flex_1()
                        .min_w(px(0.))
                        .child(
                            toggle_switch("env-ag-require-proxy", require_ag_proxy, can_act, p)
                                .when(can_act, |sw| {
                                    sw.on_mouse_up(
                                        MouseButton::Left,
                                        cx.listener(move |_, _, _, cx| {
                                            let next = !require_ag_proxy;
                                            ctrl_toggle.update(cx, |c, cx| {
                                                c.save_toggle_patch(
                                                    "env-ag-require-proxy",
                                                    next,
                                                    move |x| x.require_antigravity_proxy = next,
                                                    if next {
                                                        "已开启注入失效启动拦截"
                                                    } else {
                                                        "已关闭注入失效拦截与告警"
                                                    },
                                                    cx,
                                                );
                                            });
                                        }),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w(px(0.))
                                .gap(px(1.5))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(p.text_primary))
                                        .child("注入失效时拦截启动"),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(10.5))
                                        .text_color(rgb(p.text_muted))
                                        .child("使用 antigravity-launcher、全局 TUN 或自定义代理时可关闭"),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_shrink_0()
                        .gap(px(8.))
                        .child(
                            div()
                                .id("env-ag-recheck-btn")
                                .flex()
                                .items_center()
                                .justify_center()
                                .gap(px(5.5))
                                .h(px(29.))
                                .px(px(11.))
                                .rounded(px(9.))
                                .bg(rgb(p.secondary_btn_bg))
                                .border_1()
                                .border_color(rgb(p.secondary_btn_border))
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(p.secondary_btn_text))
                                .when(can_act, |b| {
                                    b.cursor_pointer()
                                        .hover(move |s| s.bg(rgb(recheck_hover_bg)))
                                        .active(|s| s.opacity(0.86))
                                        .on_mouse_up(
                                            MouseButton::Left,
                                            cx.listener(move |_, _, _, cx| {
                                                ctrl_recheck.update(cx, |c, cx| {
                                                    c.send_request(
                                                        PipeRequest::RecheckNow { target_id: None },
                                                        Some("反重力注入状态核验完成"),
                                                        cx,
                                                    );
                                                });
                                            }),
                                        )
                                })
                                .when(!can_act, |b| b.opacity(0.45))
                                .child(spinning_ui_icon(
                                    "env-ag-recheck-spin",
                                    "icons/ui/refresh.svg",
                                    12.5,
                                    p.secondary_btn_text,
                                    is_rechecking,
                                ))
                                .child(if is_rechecking { "核验中…" } else { "重新核验" }),
                        )
                        .child(
                            action_button(
                                "env-ag-repair-btn",
                                if tripped {
                                    "隔离期暂停"
                                } else if is_repairing {
                                    "修复中…"
                                } else {
                                    "下载并热修复"
                                },
                                if show_degraded_alert && !tripped {
                                    ButtonKind::Primary
                                } else {
                                    ButtonKind::Secondary
                                },
                                can_repair,
                                p,
                            )
                            .h(px(29.))
                            .when(can_repair, |b| {
                                b.on_mouse_up(
                                    MouseButton::Left,
                                    cx.listener(move |_, _, _, cx| {
                                        ctrl_repair.update(cx, |c, cx| {
                                            c.send_request(
                                                PipeRequest::RepairAntigravityProxy,
                                                Some("antigravity-proxy 已完成热修复并同步端口"),
                                                cx,
                                            );
                                        });
                                    }),
                                )
                            }),
                        ),
                ),
        );
    div().w_full().flex().child(ag_card)
}

#[cfg(test)]
mod tests {
    use super::mask_windows_user_path;

    #[test]
    fn masks_windows_username_in_install_paths() {
        assert_eq!(
            mask_windows_user_path(r"C:\Users\alice\AppData\Local\Programs\Antigravity"),
            r"C:\Users\***\AppData\Local\Programs\Antigravity"
        );
        assert_eq!(
            mask_windows_user_path("C:/users/bob/tools"),
            "C:/users/***/tools"
        );
        assert_eq!(
            mask_windows_user_path(r"C:\Program Files\ClaudeGuard"),
            r"C:\Program Files\ClaudeGuard"
        );
    }
}

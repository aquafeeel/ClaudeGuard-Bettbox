//! Mode B — Frost Ceramic v2 `守护总览` view.
//!
//! Layout:
//! - Upper row (47% / 53%): Hero Status Card (with 3-cell live telemetry strip) + 2×2 `客户端启动`
//! - Lower 3-column balanced row (33.5% / 35.5% / 31%): `受管进程治理` | Read-Only `出口实况探测` | `保护设置` + 24h tape

use crate::app::{ActionScope, AppController, ConsoleWindowView, EnvSubTab};
use crate::assets::{agent_icon_key, brand_icon_scaled, ui_icon};
use crate::motion::PageChoreo;
use crate::protocol::{Lifecycle, PipeRequest, TimelineStatus};
use crate::state::{ConsoleProjection, NavSection};
use crate::theme::{BadgeTone, HeroTone, ThemePalette};
use crate::views::shared::{brand_family_rank, canonical_agent_label};
use crate::widgets::controls::{
    ButtonKind, action_button, bento_card_bloom, icon_action_button, inset_box, mono_tabular,
    pulse_status_dot, spinning_action_button, spinning_ui_icon, status_dot,
};
use gpui::{
    BoxShadow, Context, Div, Entity, FontWeight, MouseButton, div, prelude::*, px, relative, rgb,
    rgba,
};

fn cleanup_toast_for_agent(agent_id: &str) -> &'static str {
    match agent_id {
        "claude" => "已结束 Claude 桌面端及孤儿进程",
        "claude-code" => "已结束 Claude Code 及孤儿进程",
        "chatgpt" => "已结束 ChatGPT / Codex 及孤儿进程",
        "codex" => "已结束 Codex CLI 及孤儿进程",
        "antigravity" => "已结束 Antigravity 及孤儿进程",
        _ => "已结束受管 AI 客户端进程",
    }
}

fn short_launch_name(agent_id: &str, fallback: &str) -> String {
    match agent_id {
        "claude" => "Claude".into(),
        "claude-code" => "Code CLI".into(),
        "chatgpt" => "ChatGPT".into(),
        "antigravity" => "Antigravity".into(),
        _ => fallback.to_string(),
    }
}

fn short_target_name(id: &str, fallback: &str) -> String {
    match id {
        "claude" => "Claude 出口".into(),
        "codex" | "chatgpt" => "Codex / OpenAI".into(),
        "antigravity" => "Antigravity 后端".into(),
        _ => fallback.to_string(),
    }
}

fn compact_target_sub(ip_display: &str) -> &str {
    match ip_display {
        "Google 后端连通探测" => "Google 后端连通",
        "仅可达性探测" => "仅连通探测",
        "暂不可达（网络波动）" => "暂不可达（波动）",
        other => other,
    }
}

pub fn render_overview(
    ctrl: Entity<AppController>,
    proj: &ConsoleProjection,
    choreo: PageChoreo,
    p: &'static ThemePalette,
    cx: &mut Context<ConsoleWindowView>,
) -> Div {
    let ctrl_r = ctrl.read(cx);
    let snap = ctrl_r.snapshot.clone();
    let busy = ctrl_r.busy_action;
    let is_demo = ctrl_r.client.is_demo();
    let recheck_all_busy = ctrl_r.is_scope_busy(&ActionScope::RecheckAll);
    let start_svc_busy = ctrl_r.is_scope_busy(&ActionScope::StartService);
    let kill_all_armed = ctrl_r.is_confirm_armed("ov-kill-all");
    let connected = proj.connected;
    let can_act = connected && !busy;

    let (proxy_port, interval_secs, require_ag_proxy, lifecycle, really_tripped) =
        if let Some(s) = snap.as_deref() {
            (
                s.config.proxy_port,
                s.config.interval_secs,
                s.config.require_antigravity_proxy,
                s.lifecycle,
                s.is_tripped(),
            )
        } else {
            (7890, 15, true, Lifecycle::Unconfigured, false)
        };
    let monitor_only = snap.as_deref().is_some_and(|s| s.config.monitor_only);
    let ip_unchanged_hold = !really_tripped
        && !monitor_only
        && proj.hero.fail_count > 0
        && snap
            .as_deref()
            .is_some_and(|s| s.launch_error.contains("未变"));
    let pre_trip_fail = !really_tripped && proj.hero.fail_count > 0 && !ip_unchanged_hold;

    // 24h compliance metrics computed once for both Hero telemetry strip and 24h mini tape.
    let mut non_empty = 0u32;
    let mut pass_bars = 0u32;
    let mini_bars_vec: Vec<Div> = proj
        .timeline_bars
        .iter()
        .map(|b| {
            let c = match b.status {
                TimelineStatus::Pass => {
                    non_empty += 1;
                    pass_bars += 1;
                    p.timeline.pass
                }
                TimelineStatus::Warn => {
                    non_empty += 1;
                    p.timeline.warn
                }
                TimelineStatus::Fail => {
                    non_empty += 1;
                    p.timeline.fail
                }
                TimelineStatus::Empty => p.timeline.empty,
            };
            div()
                .flex_1()
                .min_w(px(2.))
                .h(px(10.))
                .rounded(px(1.5))
                .bg(rgb(c))
        })
        .collect();
    let compliance_pct = if non_empty == 0 {
        "--".to_string()
    } else {
        format!("{:.1}%", (pass_bars as f64 / non_empty as f64) * 100.0)
    };

    // -------------------------------------------------------------------------
    // Upper Row Left: Hero Status Card (47%, filled middle telemetry strip)
    // -------------------------------------------------------------------------
    let hero_surf = p.hero(proj.hero.tone);
    let status_dot_color = match proj.hero.tone {
        HeroTone::Healthy => p.badge_pass.dot,
        HeroTone::Tripped => p.badge_fail.dot,
        HeroTone::DisarmedOrPaused => p.badge_warn.dot,
    };
    let status_kicker_color = match proj.hero.tone {
        HeroTone::Healthy => p.text_secondary,
        HeroTone::Tripped => p.badge_fail.text,
        HeroTone::DisarmedOrPaused => hero_surf.subtitle,
    };
    let status_kicker = proj.hero.pill_label.clone();
    let hero_title = proj.hero.title.clone();

    let primary_target = proj
        .target_cards
        .iter()
        .find(|t| t.id == "claude")
        .or_else(|| proj.target_cards.first());

    let metric_region = primary_target
        .map(|t| format!("{} · {}", t.cc_badge, t.latency_label))
        .unwrap_or_else(|| "--".into());
    let metric_mid_label = if proj.hero.is_paused {
        "暂停倒计时"
    } else {
        "出口通道"
    };
    let metric_mid_val = if proj.hero.is_paused {
        proj.hero
            .paused_remaining_text
            .clone()
            .unwrap_or_else(|| "即将恢复".into())
    } else {
        proj.hero.access_badge.clone()
    };

    let hero_actions = if !connected {
        let ctrl_start = ctrl.clone();
        let ctrl_conn = ctrl.clone();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .when(!is_demo, |row| {
                row.child(
                    spinning_action_button(
                        "ov-start-service",
                        "icons/ui/shield.svg",
                        if start_svc_busy {
                            "启动中…"
                        } else {
                            "启动守护服务"
                        },
                        ButtonKind::Primary,
                        !busy,
                        start_svc_busy,
                        p,
                    )
                    .when(!busy, |b| {
                        b.on_mouse_up(
                            MouseButton::Left,
                            cx.listener(move |_, _, _, cx| {
                                ctrl_start.update(cx, |c, cx| c.start_daemon_service(cx));
                            }),
                        )
                    }),
                )
            })
            .child(
                icon_action_button(
                    "ov-reconnect",
                    "icons/ui/refresh.svg",
                    if busy && !start_svc_busy {
                        "重连中…"
                    } else {
                        "重连服务"
                    },
                    if is_demo {
                        ButtonKind::Primary
                    } else {
                        ButtonKind::Secondary
                    },
                    !busy,
                    p,
                )
                .when(!busy, |b| {
                    b.on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |_, _, _, cx| {
                            ctrl_conn.update(cx, |c, cx| {
                                c.send_request(
                                    PipeRequest::GetSnapshot,
                                    Some("已重新连接守护服务"),
                                    cx,
                                );
                            });
                        }),
                    )
                }),
            )
    } else if lifecycle == Lifecycle::Unconfigured {
        let ctrl_onb = ctrl.clone();
        div().flex().items_center().gap(px(8.)).child(
            icon_action_button(
                "ov-open-onb",
                "icons/ui/shield.svg",
                "完成首启配置",
                ButtonKind::Primary,
                true,
                p,
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |_, _, _, cx| {
                    ctrl_onb.update(cx, |c, cx| c.open_onboarding_modal(cx));
                }),
            ),
        )
    } else if lifecycle == Lifecycle::Disarmed {
        let ctrl_rearm = ctrl.clone();
        div().flex().items_center().gap(px(8.)).child(
            icon_action_button(
                "ov-rearm",
                "icons/ui/shield.svg",
                "开启保护",
                ButtonKind::Primary,
                can_act,
                p,
            )
            .when(can_act, |b| {
                b.on_mouse_up(
                    MouseButton::Left,
                    cx.listener(move |_, _, _, cx| {
                        ctrl_rearm.update(cx, |c, cx| {
                            c.send_request(
                                PipeRequest::Rearm,
                                Some("已重新布防，恢复出口守护"),
                                cx,
                            );
                        });
                    }),
                )
            }),
        )
    } else if really_tripped {
        let ctrl_a = ctrl.clone();
        let ctrl_b = ctrl.clone();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(
                icon_action_button(
                    "ov-trip-flow-a",
                    "icons/ui/refresh.svg",
                    "复查并解封",
                    ButtonKind::Danger,
                    can_act,
                    p,
                )
                .when(can_act, |b| {
                    b.on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |_, _, _, cx| {
                            ctrl_a.update(cx, |c, cx| {
                                c.send_request(
                                    PipeRequest::RecoverSafeFlowA,
                                    Some("复查通过，已解除隔离"),
                                    cx,
                                );
                            });
                        }),
                    )
                }),
            )
            .child(
                action_button(
                    "ov-trip-flow-b",
                    "暂不用 AI · 解封",
                    ButtonKind::Secondary,
                    can_act,
                    p,
                )
                .when(can_act, |b| {
                    b.on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |_, _, _, cx| {
                            ctrl_b.update(cx, |c, cx| {
                                c.send_request(
                                    PipeRequest::DisarmAndRestoreFlowB {
                                        reason: Some("用户从总览手动停止并解封".into()),
                                    },
                                    Some("已撤防并解除隔离"),
                                    cx,
                                );
                            });
                        }),
                    )
                }),
            )
    } else {
        let ctrl_chk = ctrl.clone();
        let ctrl_pause = ctrl.clone();

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(
                spinning_action_button(
                    "ov-recheck-now",
                    "icons/ui/refresh.svg",
                    if recheck_all_busy {
                        "核验中…"
                    } else {
                        "立即核验"
                    },
                    ButtonKind::Primary,
                    can_act,
                    recheck_all_busy,
                    p,
                )
                .when(can_act, |b| {
                    b.on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |_, _, _, cx| {
                            ctrl_chk.update(cx, |c, cx| {
                                c.send_request(
                                    PipeRequest::RecheckNow { target_id: None },
                                    Some("已完成出口核验"),
                                    cx,
                                );
                            });
                        }),
                    )
                }),
            )
            .child(
                action_button(
                    "ov-pause-30m",
                    if proj.hero.is_paused {
                        "恢复守护"
                    } else {
                        "暂停 30m"
                    },
                    ButtonKind::Secondary,
                    can_act,
                    p,
                )
                .when(can_act, |b| {
                    b.on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |_, _, _, cx| {
                            ctrl_pause.update(cx, |c, cx| c.toggle_pause_30m(cx));
                        }),
                    )
                }),
            )
    };

    // Keep the protection explanation visible even when a probe has a valid IP.
    let hero_subtitle_el = div()
        .flex()
        .flex_col()
        .gap(px(2.5))
        .text_size(px(11.5))
        .line_height(px(16.))
        .text_color(rgb(hero_surf.subtitle))
        .child(proj.hero.subtitle.clone())
        .when_some(proj.tripped_card.as_ref(), |el, diag| {
            el.child(mono_tabular(format!("期望 {}", diag.expected_summary)))
                .child(
                    mono_tabular(format!("实测 {}", diag.observed_summary))
                        .text_color(rgb(p.badge_fail.text)),
                )
        });

    let hero_telemetry_strip = div()
        .flex()
        .items_center()
        .w_full()
        .gap(px(7.))
        .child(
            inset_box(p)
                .flex_1()
                .flex_basis(px(0.))
                .px(px(10.))
                .py(px(6.5))
                .gap(px(1.5))
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(rgb(p.text_muted))
                        .child("主出口"),
                )
                .child(
                    mono_tabular(metric_region)
                        .truncate()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text_primary)),
                ),
        )
        .child(
            inset_box(p)
                .flex_1()
                .flex_basis(px(0.))
                .px(px(10.))
                .py(px(6.5))
                .gap(px(1.5))
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(rgb(p.text_muted))
                        .child(metric_mid_label),
                )
                .child(
                    mono_tabular(metric_mid_val)
                        .truncate()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(if proj.hero.is_paused {
                            p.badge_warn.text
                        } else {
                            p.text_primary
                        })),
                ),
        )
        .child(
            inset_box(p)
                .flex_1()
                .flex_basis(px(0.))
                .px(px(10.))
                .py(px(6.5))
                .gap(px(1.5))
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(rgb(p.text_muted))
                        .child("24h 历史探测通过率"),
                )
                .child(
                    mono_tabular(compliance_pct.clone())
                        .truncate()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(if really_tripped {
                            p.badge_fail.text
                        } else if non_empty == 0 {
                            p.text_muted
                        } else {
                            p.text_primary
                        })),
                ),
        );

    let hero_pose = choreo.tile(0, 0);
    let hero_card = bento_card_bloom(p, 18.0, 16.0, hero_pose)
        .flex_1()
        .bg(rgba(hero_surf.bg))
        .border_color(rgba(hero_surf.border))
        .justify_between()
        .gap(px(12.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(5.5))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .child(pulse_status_dot(
                            "hero-status-pulse",
                            status_dot_color,
                            7.5,
                            connected && (proj.hero.tone == HeroTone::Healthy || really_tripped),
                        ))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(status_kicker_color))
                                .child(status_kicker),
                        ),
                )
                .child(
                    div()
                        .text_size(px(22.))
                        .font_weight(FontWeight::BOLD)
                        .line_height(px(27.))
                        .text_color(rgb(hero_surf.title))
                        .child(hero_title),
                )
                .child(hero_subtitle_el),
        )
        .when(!really_tripped, |c| c.child(hero_telemetry_strip))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(hero_actions)
                .child({
                    let (foot_label, foot_val) = if proj.hero.is_paused || snap.is_none() {
                        ("端口", format!(":{proxy_port}"))
                    } else {
                        ("轮询", format!("{interval_secs}s"))
                    };
                    div()
                        .flex()
                        .items_center()
                        .flex_shrink_0()
                        .gap(px(4.))
                        .text_size(px(11.))
                        .text_color(rgb(p.text_muted))
                        .child(foot_label)
                        .child(mono_tabular(foot_val))
                }),
        );
    let hero_slot = div()
        .w(relative(0.47))
        .flex_shrink_0()
        .flex()
        .child(hero_card);

    // -------------------------------------------------------------------------
    // Upper Row Right: Dedicated 2x2 Safe Launch Deck (53%)
    // -------------------------------------------------------------------------
    let deck_ok = connected && proj.hero.can_launch;
    let deck_crisis = really_tripped || (pre_trip_fail && !monitor_only);
    let deck_dot_color = if deck_crisis || !connected {
        p.badge_fail.dot
    } else if deck_ok {
        p.badge_pass.dot
    } else {
        p.badge_warn.dot
    };
    let deck_text_color = if deck_crisis {
        p.badge_fail.text
    } else {
        p.text_secondary
    };
    let deck_badge = if !connected {
        "离线锁定"
    } else if really_tripped {
        "熔断锁定"
    } else if pre_trip_fail {
        "预警锁定"
    } else if deck_ok {
        "门禁放行"
    } else if proj.hero.is_paused {
        "守护已暂停"
    } else if lifecycle == Lifecycle::Disarmed {
        "已撤防"
    } else {
        "待核验"
    };

    let mut pad_cards: Vec<Div> = proj
        .launch_apps
        .iter()
        .take(4)
        .enumerate()
        .map(|(pad_idx, app)| {
            let pad_pose = choreo.inner_bloom(0, pad_idx);
            let ctrl_l = ctrl.clone();
            let aid = app.agent_id.clone();
            let paths = app.install_paths.clone();
            let hard_locked = !connected
                || really_tripped
                || pre_trip_fail
                || app.quarantined
                || app.ag_proxy_blocked;
            let standby_locked = !hard_locked && !proj.hero.can_launch;
            let unlocked = !hard_locked && !standby_locked;

            let dot_rgb = if hard_locked {
                p.badge_fail.dot
            } else if standby_locked {
                if app.orphan_count > 0 {
                    p.badge_warn.dot
                } else {
                    p.text_muted
                }
            } else if app.orphan_count > 0 {
                p.badge_warn.dot
            } else if !app.installed {
                p.text_muted
            } else {
                p.badge_pass.dot
            };

            let sub_text = if hard_locked {
                if app.ag_proxy_blocked {
                    "注入缺失".to_string()
                } else if !connected {
                    "服务离线".to_string()
                } else {
                    "禁止启动".to_string()
                }
            } else if standby_locked {
                if !app.installed {
                    "未安装".to_string()
                } else if proj.hero.is_paused {
                    "已暂停".to_string()
                } else if lifecycle == Lifecycle::Disarmed {
                    "已撤防".to_string()
                } else {
                    "等待核验".to_string()
                }
            } else if !app.installed {
                "未安装".to_string()
            } else if app.agent_id == "antigravity" && app.ag_proxy_ready {
                if app.orphan_count > 0 {
                    format!("注入正常 · {} 孤儿", app.orphan_count)
                } else {
                    format!("{} 运行 · 注入正常", app.running_count)
                }
            } else if app.orphan_count > 0 {
                format!("{} 运行 · {} 孤儿", app.running_count, app.orphan_count)
            } else if app.agent_id == "antigravity" && !require_ag_proxy {
                format!("{} 运行 · 自定义代理", app.running_count)
            } else {
                format!("{} 运行 · 合规", app.running_count)
            };

            let sub_color = if hard_locked {
                p.badge_fail.text
            } else if standby_locked {
                p.text_muted
            } else if app.orphan_count > 0 {
                p.badge_warn.text
            } else {
                p.text_secondary
            };

            let (pill_bg, pill_border, pill_icon, pill_icon_color, pill_txt, pill_label) =
                if hard_locked {
                    (
                        rgba(p.badge_fail.bg),
                        rgba(p.hero_tripped.border),
                        "icons/ui/lock.svg",
                        p.badge_fail.text,
                        p.badge_fail.text,
                        "锁定",
                    )
                } else if standby_locked {
                    let label = if proj.hero.is_paused {
                        "已暂停"
                    } else if lifecycle == Lifecycle::Disarmed {
                        "待布防"
                    } else {
                        "待核验"
                    };
                    (
                        rgb(p.card_bg),
                        rgb(p.card_border),
                        "icons/ui/clock.svg",
                        p.text_muted,
                        p.text_muted,
                        label,
                    )
                } else {
                    (
                        rgb(p.card_bg),
                        rgb(p.secondary_btn_border),
                        "icons/ui/play.svg",
                        p.accent_soft_text,
                        p.text_primary,
                        "启动",
                    )
                };

            let hover_bg = p.sidebar_hover_bg;
            let hover_border = p.card_hover_border;
            let can_click = connected && !busy && app.installed;

            let mut card = div()
                .id(gpui::ElementId::Name(
                    format!("ov-launch-{}", app.agent_id).into(),
                ))
                .flex()
                .flex_col()
                .justify_between()
                .min_w(px(0.))
                .p(px(10.5))
                .gap(px(9.))
                .rounded(px(11.))
                .bg(rgb(p.inset_bg))
                .border_1()
                .border_color(if hard_locked && really_tripped {
                    rgba(p.hero_tripped.border)
                } else {
                    rgb(p.inset_border)
                })
                .when(!pad_pose.is_settled(), |c| {
                    c.opacity(pad_pose.opacity.clamp(0.0, 1.0))
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(7.5))
                                .min_w(px(0.))
                                .flex_1()
                                .child(brand_icon_scaled(
                                    &app.agent_id,
                                    25.0,
                                    7.0,
                                    p.is_dark,
                                    pad_pose.scale,
                                ))
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.text_primary))
                                        .child(short_launch_name(&app.agent_id, &app.label)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_shrink_0()
                                .items_center()
                                .gap(px(3.5))
                                .px(px(8.))
                                .py(px(2.5))
                                .rounded(px(999.))
                                .bg(pill_bg)
                                .border_1()
                                .border_color(pill_border)
                                .when(unlocked, |pill| {
                                    pill.shadow(vec![
                                        BoxShadow::new(
                                            px(0.),
                                            px(1.),
                                            rgba(p.specular_top_rgba).into(),
                                        )
                                        .inset(),
                                        BoxShadow::new(px(0.), px(1.), rgba(p.shadow_rgba).into())
                                            .blur_radius(px(2.5)),
                                    ])
                                })
                                .text_size(px(10.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(pill_txt))
                                .child(ui_icon(pill_icon, 9.5, pill_icon_color))
                                .child(pill_label),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.5))
                        .child(status_dot(dot_rgb, 5.5))
                        .child(
                            mono_tabular(sub_text)
                                .truncate()
                                .text_size(px(10.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(sub_color)),
                        ),
                );

            if can_click {
                card = card
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(hover_bg)).border_color(rgb(hover_border)))
                    .active(|s| s.opacity(0.90))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |_, _, _, cx| {
                            ctrl_l.update(cx, |c, cx| {
                                c.launch_app_with_gate(aid.clone(), paths.clone(), cx);
                            });
                        }),
                    );
            }
            div()
                .flex_1()
                .flex_basis(px(0.))
                .min_w(px(0.))
                .flex()
                .child(card.flex_1())
        })
        .collect();

    let pads_row1 = div()
        .flex()
        .w_full()
        .gap(px(8.))
        .children(pad_cards.drain(0..pad_cards.len().min(2)));
    let pads_row2 = div().flex().w_full().gap(px(8.)).children(pad_cards);

    let deck_pose = choreo.tile(0, 1);
    let launch_deck = bento_card_bloom(p, 16.0, 14.0, deck_pose)
        .flex_1()
        .min_w(px(0.))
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
                        .gap(px(6.))
                        .child(ui_icon(
                            if really_tripped {
                                "icons/ui/shield_alert.svg"
                            } else {
                                "icons/ui/shield.svg"
                            },
                            14.0,
                            deck_text_color,
                        ))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.text_primary))
                                .child("客户端启动"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.5))
                        .child(status_dot(deck_dot_color, 5.5))
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_weight(if deck_crisis {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .text_color(rgb(deck_text_color))
                                .child(deck_badge),
                        ),
                ),
        )
        .child(pads_row1)
        .child(pads_row2);
    let deck_slot = div().flex_1().min_w(px(0.)).flex().child(launch_deck);

    // -------------------------------------------------------------------------
    // Lower Row Col 1: Managed Processes (33.5%)
    // -------------------------------------------------------------------------
    let total_running: usize = proj.agent_statuses.iter().map(|a| a.running_count).sum();
    let total_orphans: usize = proj.agent_statuses.iter().map(|a| a.orphan_count).sum();
    let ctrl_kill_all = ctrl.clone();
    let ctrl_sweep = ctrl.clone();

    // Group managed agents by brand family (Claude + Claude Code, ChatGPT + Codex CLI, Antigravity)
    // so matching brand colors & icons stay visually cohesive instead of interleaved.
    let mut sorted_agents: Vec<_> = proj.agent_statuses.iter().collect();
    sorted_agents.sort_by_key(|a| brand_family_rank(&a.id));

    let proc_rows = sorted_agents
        .into_iter()
        .take(5)
        .enumerate()
        .map(|(row_idx, a)| {
            let row_pose = choreo.inner_bloom(1, row_idx);
            let can_kill = can_act && (a.running_count > 0 || a.orphan_count > 0);
            let aid = a.id.clone();
            let toast = cleanup_toast_for_agent(&a.id);
            let ctrl_k = ctrl.clone();
            let stat_txt = if a.orphan_count > 0 {
                format!("{} 运行 · {} 孤儿", a.running_count, a.orphan_count)
            } else {
                format!("{} 运行", a.running_count)
            };
            let stat_color = if a.orphan_count > 0 {
                p.badge_warn.text
            } else {
                p.text_muted
            };
            let hover_bg = p.sidebar_hover_bg;
            let icon_key = agent_icon_key(&a.id, &a.kind);
            let display_name = canonical_agent_label(&a.id, &a.name).to_string();

            let row = div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.))
                .py(px(5.5))
                .px(px(5.))
                .rounded(px(8.))
                .hover(move |s| s.bg(rgb(hover_bg)))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.5))
                        .min_w(px(0.))
                        .flex_1()
                        .child(brand_icon_scaled(
                            icon_key,
                            19.0,
                            5.5,
                            p.is_dark,
                            row_pose.scale,
                        ))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(p.text_primary))
                                .child(display_name),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_shrink_0()
                        .gap(px(6.))
                        .child(
                            mono_tabular(stat_txt)
                                .text_size(px(10.5))
                                .text_color(rgb(stat_color)),
                        )
                        .child(
                            action_button(
                                gpui::ElementId::Name(format!("ov-kill-{}", a.id).into()),
                                "结束进程",
                                ButtonKind::Ghost,
                                can_kill,
                                p,
                            )
                            .h(px(22.))
                            .px(px(7.))
                            .text_size(px(10.5))
                            .when(can_kill, |b| {
                                b.on_mouse_up(
                                    MouseButton::Left,
                                    cx.listener(move |_, _, _, cx| {
                                        ctrl_k.update(cx, |c, cx| {
                                            c.send_request(
                                                PipeRequest::ForceKillAgent {
                                                    agent_id: Some(aid.clone()),
                                                    include_cli: true,
                                                },
                                                Some(toast),
                                                cx,
                                            );
                                        });
                                    }),
                                )
                            }),
                        ),
                );
            row_pose.apply(row)
        });

    let kill_all_enabled = can_act && (total_running > 0 || total_orphans > 0);
    let procs_pose = choreo.tile(1, 0);
    let col_procs = bento_card_bloom(p, 15.0, 14.0, procs_pose)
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
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.text_primary))
                                .child("受管进程治理"),
                        )
                        .child(
                            action_button(
                                "ov-kill-all",
                                if kill_all_armed {
                                    "确认结束全部？"
                                } else {
                                    "结束全部"
                                },
                                if kill_all_armed {
                                    ButtonKind::DangerSoft
                                } else {
                                    ButtonKind::Ghost
                                },
                                kill_all_enabled,
                                p,
                            )
                            .h(px(23.))
                            .px(px(8.))
                            .text_size(px(10.5))
                            .when(kill_all_enabled, |b| {
                                b.on_mouse_up(
                                    MouseButton::Left,
                                    cx.listener(move |_, _, _, cx| {
                                        ctrl_kill_all.update(cx, |c, cx| {
                                            if c.arm_or_consume_confirm("ov-kill-all", cx) {
                                                c.send_request(
                                                    PipeRequest::ForceKillAgent {
                                                        agent_id: None,
                                                        include_cli: true,
                                                    },
                                                    Some("已结束全部受管 AI 客户端进程"),
                                                    cx,
                                                );
                                            }
                                        });
                                    }),
                                )
                            }),
                        ),
                )
                .child(div().flex().flex_col().gap(px(2.)).children(proc_rows)),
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
                    mono_tabular(format!("{total_running} 运行 · {total_orphans} 孤儿"))
                        .text_size(px(11.))
                        .text_color(rgb(p.text_muted)),
                )
                .child(if total_orphans > 0 {
                    let sweep_hover_bg = p.sidebar_hover_bg;
                    let sweep_hover_border = p.card_hover_border;
                    div()
                        .id("ov-sweep-orphans")
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .px(px(8.))
                        .py(px(2.5))
                        .rounded(px(7.))
                        .bg(rgb(p.inset_bg))
                        .border_1()
                        .border_color(rgb(p.inset_border))
                        .hover(move |s| {
                            s.bg(rgb(sweep_hover_bg))
                                .border_color(rgb(sweep_hover_border))
                        })
                        .active(|s| s.opacity(0.88))
                        .child(status_dot(p.badge_warn.dot, 5.0))
                        .child(
                            div()
                                .text_size(px(10.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(p.text_secondary))
                                .child("结束孤儿进程"),
                        )
                        .on_mouse_up(
                            MouseButton::Left,
                            cx.listener(move |_, _, _, cx| {
                                ctrl_sweep.update(cx, |c, cx| {
                                    c.send_request(
                                        PipeRequest::SweepOrphans,
                                        Some("已结束全部孤儿进程"),
                                        cx,
                                    );
                                });
                            }),
                        )
                        .into_any_element()
                } else {
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(p.text_muted))
                        .child("无孤儿进程")
                        .into_any_element()
                }),
        );
    let procs_slot = div()
        .w(relative(0.335))
        .flex_shrink_0()
        .flex()
        .child(col_procs);

    // -------------------------------------------------------------------------
    // Lower Row Col 2: Read-Only Live Egress Telemetry (35.5%)
    // -------------------------------------------------------------------------
    let ctrl_to_targets = ctrl.clone();
    let extra_targets = proj.target_cards.len().saturating_sub(3);
    let egress_rows = proj
        .target_cards
        .iter()
        .take(3)
        .enumerate()
        .map(|(row_idx, t)| {
            let row_pose = choreo.inner_bloom(2, row_idx);
            let is_fail = t.badge_tone == BadgeTone::Fail;
            let is_warn = t.badge_tone == BadgeTone::Warn;
            let is_pass = t.badge_tone == BadgeTone::Pass;
            let status_color = if is_fail {
                p.badge_fail.text
            } else if is_warn {
                p.badge_warn.text
            } else if is_pass {
                p.text_primary
            } else {
                p.text_muted
            };
            let status_txt = if is_fail {
                format!("{} · 越界", t.cc_badge)
            } else if is_warn {
                if t.cc_badge == "--" || t.cc_badge == "TLS" {
                    t.state_label.clone()
                } else {
                    format!("{} · 待确认", t.cc_badge)
                }
            } else if !is_pass {
                t.state_label.clone()
            } else if t.cc_badge == "TLS" {
                "代理连通".to_string()
            } else {
                format!("{} · 合规", t.cc_badge)
            };
            let tid = t.id.clone();
            let tname = t.name.clone();
            let ip_copy = t.ip_display.clone();
            let ip_copyable = ip_copy.chars().any(|c| c.is_ascii_digit()) && !ip_copy.contains('*');
            let target_busy = ctrl_r.is_scope_busy(&ActionScope::RecheckTarget(t.id.clone()));
            let ctrl_rt = ctrl.clone();
            let ctrl_ip = ctrl.clone();
            let hover_bg = p.sidebar_hover_bg;

            let row_box = inset_box(p)
                .flex_row()
                .items_center()
                .justify_between()
                .px(px(10.))
                .py(px(8.5))
                .gap(px(8.))
                .when(is_fail, |box_d| {
                    box_d
                        .bg(rgba(p.badge_fail.bg))
                        .border_color(rgba(p.hero_tripped.border))
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .min_w(px(0.))
                        .flex_1()
                        .child(brand_icon_scaled(
                            &t.id,
                            23.0,
                            6.5,
                            p.is_dark,
                            row_pose.scale,
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w(px(0.))
                                .flex_1()
                                .gap(px(1.5))
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.text_primary))
                                        .child(short_target_name(&t.id, &t.name)),
                                )
                                .child({
                                    let mut ip_el = div()
                                        .id(gpui::ElementId::Name(
                                            format!("ov-copy-ip-{}", t.id).into(),
                                        ))
                                        .child(
                                            mono_tabular(
                                                compact_target_sub(&t.ip_display).to_string(),
                                            )
                                            .truncate()
                                            .text_size(px(10.5))
                                            .text_color(rgb(p.text_muted)),
                                        );
                                    if ip_copyable {
                                        let ip_str = ip_copy.clone();
                                        ip_el = ip_el
                                            .cursor_pointer()
                                            .hover(move |s| s.text_color(rgb(p.text_primary)))
                                            .on_mouse_up(
                                                MouseButton::Left,
                                                cx.listener(move |_, _, _, cx| {
                                                    let ip = ip_str.clone();
                                                    ctrl_ip.update(cx, |c, cx| {
                                                        c.copy_to_clipboard(ip, "出口 IP", cx);
                                                    });
                                                }),
                                            );
                                    }
                                    ip_el
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_shrink_0()
                        .gap(px(7.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_end()
                                .gap(px(1.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(5.))
                                        .when(is_pass, |row| {
                                            row.child(status_dot(p.badge_pass.dot, 5.5))
                                        })
                                        .child(
                                            mono_tabular(status_txt)
                                                .text_size(px(11.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(status_color)),
                                        ),
                                )
                                .child(
                                    mono_tabular(t.latency_label.clone())
                                        .text_size(px(10.))
                                        .text_color(rgb(p.text_muted)),
                                ),
                        )
                        .child({
                            let mut btn = div()
                                .id(gpui::ElementId::Name(format!("ov-recheck-{}", t.id).into()))
                                .flex()
                                .items_center()
                                .justify_center()
                                .w(px(24.))
                                .h(px(24.))
                                .rounded(px(7.))
                                .bg(rgb(p.card_bg))
                                .border_1()
                                .border_color(rgb(p.card_border))
                                .child(spinning_ui_icon(
                                    gpui::ElementId::Name(format!("ov-spin-{}", t.id).into()),
                                    "icons/ui/refresh.svg",
                                    11.5,
                                    p.text_secondary,
                                    target_busy,
                                ));
                            if can_act {
                                btn = btn
                                    .cursor_pointer()
                                    .hover(move |s| {
                                        s.bg(rgb(hover_bg)).border_color(rgb(p.line_strong))
                                    })
                                    .active(|s| s.opacity(0.85))
                                    .on_mouse_up(
                                        MouseButton::Left,
                                        cx.listener(move |_, _, _, cx| {
                                            let id = tid.clone();
                                            let msg = format!("已完成重检：{tname}");
                                            ctrl_rt.update(cx, |c, cx| {
                                                c.send_request_msg(
                                                    PipeRequest::RecheckNow {
                                                        target_id: Some(id),
                                                    },
                                                    Some(msg),
                                                    cx,
                                                );
                                            });
                                        }),
                                    );
                            }
                            btn
                        }),
                );
            row_pose.apply(row_box)
        });

    let egress_pose = choreo.tile(1, 1);
    let col_egress = bento_card_bloom(p, 15.0, 14.0, egress_pose)
        .flex_1()
        .justify_between()
        .gap(px(10.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(9.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.text_primary))
                                .child("出口实况探测"),
                        )
                        .child(
                            mono_tabular(
                                if matches!(
                                    proj.hero.checked_age_text.as_str(),
                                    "尚未检测" | "等待快照"
                                ) {
                                    proj.hero.checked_age_text.clone()
                                } else {
                                    format!("最近 · {}", proj.hero.checked_age_text)
                                },
                            )
                            .text_size(px(10.5))
                            .text_color(rgb(p.text_muted)),
                        ),
                )
                .child(div().flex().flex_col().gap(px(8.)).children(egress_rows)),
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
                        .child(if extra_targets > 0 {
                            format!("另有 {extra_targets} 项目标")
                        } else {
                            "仅只读核验 · 不改代理".into()
                        }),
                )
                .child(
                    div()
                        .id("ov-to-targets")
                        .cursor_pointer()
                        .text_size(px(11.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(p.link_text))
                        .hover(move |s| s.text_color(rgb(p.link_hover_text)))
                        .child("白名单配置 →")
                        .on_mouse_up(
                            MouseButton::Left,
                            cx.listener(move |_, _, _, cx| {
                                ctrl_to_targets.update(cx, |c, cx| {
                                    c.set_nav(NavSection::Targets, cx);
                                });
                            }),
                        ),
                ),
        );
    let egress_slot = div()
        .w(relative(0.355))
        .flex_shrink_0()
        .flex()
        .child(col_egress);

    // -------------------------------------------------------------------------
    // Lower Row Col 3: setup shortcuts and historical probe results.
    // -------------------------------------------------------------------------
    let ctrl_setup = ctrl.clone();
    let ctrl_notify = ctrl.clone();
    let ctrl_advanced = ctrl.clone();
    let ctrl_to_audit = ctrl.clone();
    let shield_pose = choreo.tile(1, 2);
    let col_shield = bento_card_bloom(p, 15.0, 14.0, shield_pose)
        .flex_1()
        .min_w(px(0.))
        .justify_between()
        .gap(px(10.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text_primary))
                        .child("保护设置"),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .line_height(px(16.))
                        .text_color(rgb(p.text_secondary))
                        .child("先设置固定出口 IP，再检查保护状态。IP 异常时可结束客户端进程并发送通知。"),
                )
                .child(
                    action_button("ov-fixed-ip", "设置固定 IP", ButtonKind::Primary, true, p)
                        .on_mouse_up(MouseButton::Left, cx.listener(move |_, _, _, cx| {
                            ctrl_setup.update(cx, |c, cx| c.open_onboarding_modal(cx));
                        })),
                )
                .child(
                    action_button("ov-notify-setup", "通知设置", ButtonKind::Secondary, true, p)
                        .on_mouse_up(MouseButton::Left, cx.listener(move |_, _, _, cx| {
                            ctrl_notify.update(cx, |c, cx| c.set_nav(NavSection::Notify, cx));
                        })),
                )
                .child(
                    action_button("ov-advanced", "高级防护 →", ButtonKind::Ghost, true, p)
                        .on_mouse_up(MouseButton::Left, cx.listener(move |_, _, _, cx| {
                            ctrl_advanced.update(cx, |c, cx| {
                                c.env_tab = EnvSubTab::Shield;
                                c.set_nav(NavSection::Environment, cx);
                            });
                        })),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(rgb(p.text_muted))
                        .child("QUIC、DNS 和 IPv6 等选项在高级防护中调整。"),
                ),
        )
        .child(
            div()
                .id("ov-mini-timeline")
                .cursor_pointer()
                .flex()
                .flex_col()
                .gap(px(6.))
                .pt(px(9.))
                .border_t_1()
                .border_color(rgb(p.card_border))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(p.text_muted))
                                .child("24h 历史探测通过率"),
                        )
                        .child(
                            mono_tabular(compliance_pct)
                                .text_size(px(11.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.text_secondary)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(1.5))
                        .children(mini_bars_vec),
                )
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(rgb(p.text_muted))
                        .child("历史记录仅供参考，当前保护状态以上方为准。"),
                )
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(move |_, _, _, cx| {
                        ctrl_to_audit.update(cx, |c, cx| c.set_nav(NavSection::Audit, cx));
                    }),
                ),
        );
    let shield_slot = div().flex_1().min_w(px(0.)).flex().child(col_shield);

    div()
        .flex()
        .flex_col()
        .w_full()
        .flex_1()
        .min_w(px(0.))
        .gap(px(11.))
        .child(
            div()
                .flex()
                .flex_row()
                .w_full()
                .min_w(px(0.))
                .gap(px(11.))
                .child(hero_slot)
                .child(deck_slot),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .w_full()
                .flex_1()
                .min_w(px(0.))
                .gap(px(11.))
                .child(procs_slot)
                .child(egress_slot)
                .child(shield_slot),
        )
}

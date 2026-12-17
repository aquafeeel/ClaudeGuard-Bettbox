//! Guided additive Bettbox setup. Export and runtime verification remain separate stages.
use crate::app::{AppController, ConsoleWindowView};
use crate::protocol::{
    LandingSlotInput, MihomoNodeInfo, OperationReceipt, OperationStatus, PipeRequest, PipeResponse,
};
use crate::theme::ThemePalette;
use crate::views::shared::labeled_field;
use crate::widgets::controls::{ButtonKind, action_button, bento_card};
use gpui::{Context, Div, Entity, MouseButton, div, prelude::*, px, rgb, rgba};

pub const APPS: [(&str, &str, &str); 3] = [
    ("claude", "Claude Desktop", "Claude.exe"),
    ("chatgpt", "ChatGPT", "ChatGPT.exe"),
    ("antigravity", "Antigravity", "Antigravity.exe"),
];

#[derive(Default)]
pub struct SetupState {
    pub open: bool,
    pub initialized: bool,
    pub loading: bool,
    pub saving: bool,
    pub nodes: Vec<MihomoNodeInfo>,
    pub relay: String,
    pub installed: Vec<String>,
    pub selected_agents: Vec<String>,
    pub expected_ip: String,
    pub host: String,
    pub port: String,
    pub username: String,
    pub password: String,
    pub note: String,
    pub error: Option<String>,
    pub receipt: Option<OperationReceipt>,
    pub use_selection_for_onboarding: bool,
}

impl SetupState {
    pub fn invalidate_export(&mut self) {
        self.receipt = None;
        self.use_selection_for_onboarding = false;
        self.error = None;
    }

    pub fn validate_probe(
        &self,
        probe: &crate::protocol::OnboardingProbeResult,
    ) -> Result<(), String> {
        let expected = self
            .expected_ip
            .trim()
            .parse::<std::net::IpAddr>()
            .map_err(|_| "请返回 Bettbox 向导填写供应商提供的住宅固定出口 IP".to_string())?;
        let actual = probe
            .probe
            .as_ref()
            .filter(|p| p.reachable)
            .and_then(|p| p.ip.as_deref())
            .and_then(|ip| ip.trim().parse::<std::net::IpAddr>().ok());
        if actual != Some(expected) {
            return Err(format!(
                "探测出口与填写的住宅固定 IP {expected} 不一致，尚未绑定。请检查 Bettbox 脚本加载和住宅代理后重新探测。"
            ));
        }
        Ok(())
    }

    pub fn process_names(&self) -> Vec<String> {
        APPS.iter()
            .filter(|(id, _, _)| self.selected_agents.iter().any(|a| a == id))
            .flat_map(|(id, _, process)| {
                let mut names = vec![(*process).to_string()];
                match *id {
                    "chatgpt" => names.extend(["ChatGPT Classic.exe".into(), "codex.exe".into()]),
                    "antigravity" => names.extend([
                        "Antigravity IDE.exe".into(),
                        "language_server_windows_x64.exe".into(),
                    ]),
                    _ => {}
                }
                names
            })
            .collect()
    }

    pub fn slot(&self) -> Result<LandingSlotInput, String> {
        if !self.nodes.iter().any(|node| node.name == self.relay) {
            return Err("请先选择一个 Bettbox 已有机场节点".into());
        }
        let host = self.host.trim();
        if host.is_empty()
            || host.contains("://")
            || host.chars().any(char::is_whitespace)
            || host.contains('/')
        {
            return Err("请填写住宅 SOCKS5 主机或 IP，不含协议、路径和空格".into());
        }
        let port = self
            .port
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|p| *p > 0)
            .ok_or("SOCKS5 端口必须为 1–65535 的整数")?;
        if self.process_names().is_empty() {
            return Err("请至少选择一个需要保护的应用".into());
        }
        Ok(LandingSlotInput {
            slot: "A".into(),
            name: "住宅固定出口".into(),
            enabled: true,
            server: host.into(),
            port,
            username: self.username.clone(),
            password: (!self.password.is_empty()).then(|| self.password.clone()),
            clear_password: false,
            udp: false,
        })
    }
}

impl AppController {
    pub fn open_setup_modal(&mut self, cx: &mut Context<Self>) {
        self.setup.open = true;
        self.show_onboarding = false;
        self.onboarding_dismissed = true;
        if !self.setup.initialized {
            self.setup.initialized = true;
            if let Some(snapshot) = &self.snapshot {
                self.setup.selected_agents = snapshot.config.guarded_agents.clone();
                if let Some(slot) = snapshot.mihomo.landing_slots.iter().find(|s| s.slot == "A") {
                    self.setup.host = slot.server.clone();
                    self.setup.port = slot.port.to_string();
                    self.setup.username = slot.username.clone();
                }
            }
            let host = self.setup.host.clone();
            let port = self.setup.port.clone();
            let user = self.setup.username.clone();
            self.inputs
                .setup_host
                .update(cx, |i, cx| i.set_text_silent(&host, cx));
            self.inputs
                .setup_port
                .update(cx, |i, cx| i.set_text_silent(&port, cx));
            self.inputs
                .setup_user
                .update(cx, |i, cx| i.set_text_silent(&user, cx));
        }
        if self.setup.nodes.is_empty() && !self.setup.loading {
            self.discover_setup(cx);
        }
        cx.notify();
    }

    pub fn discover_setup(&mut self, cx: &mut Context<Self>) {
        if self.setup.loading || self.setup.saving {
            return;
        }
        self.setup.loading = true;
        self.setup.error = None;
        let client = self.client.clone();
        cx.spawn(async move |this, cx| {
            let (res, inventory) = cx
                .background_executor()
                .spawn(async move {
                    let res = client.exchange(PipeRequest::DiscoverBettboxSetup);
                    let inventory = client.exchange(PipeRequest::ProbeOnboarding);
                    (res, inventory)
                })
                .await;
            let _ = this.update(cx, |c, cx| {
                c.setup.loading = false;
                match res {
                    Ok(PipeResponse::BettboxSetup { nodes, note }) => {
                        if !nodes.iter().any(|n| n.name == c.setup.relay) {
                            c.setup.relay.clear();
                            c.setup.invalidate_export();
                        }
                        c.setup.nodes = nodes;
                        c.setup.note = note;
                    }
                    Ok(PipeResponse::Error { message, .. }) => c.setup.error = Some(message),
                    Err(e) => c.setup.error = Some(e.to_string()),
                    _ => {
                        c.setup.error =
                            Some("服务返回了无法识别的节点列表，请升级服务后重试".into())
                    }
                }
                match inventory {
                    Ok(PipeResponse::OnboardingProbe { probe }) => {
                        c.setup.installed = probe.installed_agents
                    }
                    _ => {
                        c.setup.installed.clear();
                        c.setup
                            .note
                            .push_str(" · 应用安装检测未完成，可按实际安装情况勾选支持的应用。");
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn export_setup(&mut self, cx: &mut Context<Self>) {
        if self.setup.saving || self.setup.loading {
            return;
        }
        let slot = match self.setup.slot() {
            Ok(slot) => slot,
            Err(e) => {
                self.setup.error = Some(e);
                cx.notify();
                return;
            }
        };
        let req = PipeRequest::ApplyBettboxSetup {
            relay_node: self.setup.relay.clone(),
            slot,
            process_names: self.setup.process_names(),
        };
        let client = self.client.clone();
        self.setup.saving = true;
        self.setup.error = None;
        self.setup.receipt = None;
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { client.exchange(req) })
                .await;
            let _ = this.update(cx, |c, cx| {
                c.setup.saving = false;
                match res {
                    Ok(PipeResponse::Ack {
                        receipt: Some(receipt),
                        snapshot,
                    }) => {
                        if let Some(snapshot) = snapshot {
                            c.apply_snapshot(*snapshot, cx);
                        }
                        if receipt.status == OperationStatus::Failed || receipt.error.is_some() {
                            c.setup.error =
                                Some(receipt.error.clone().unwrap_or_else(|| {
                                    "保存或导出失败，请检查下方回执后重试".into()
                                }));
                        }
                        c.setup.receipt = Some(receipt);
                        c.setup.password.clear();
                        c.inputs
                            .setup_password
                            .update(cx, |i, cx| i.set_text_silent("", cx));
                    }
                    Ok(PipeResponse::Error { message, .. }) => c.setup.error = Some(message),
                    Err(e) => c.setup.error = Some(e.to_string()),
                    _ => {
                        c.setup.error =
                            Some("未收到导出回执，无法确认结果。请重试并核对导出文件。".into())
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

pub fn render_setup_modal(
    ctrl: Entity<AppController>,
    p: &'static ThemePalette,
    cx: &mut Context<ConsoleWindowView>,
) -> gpui::Stateful<Div> {
    let c = ctrl.read(cx);
    let busy = c.setup.loading || c.setup.saving;
    let loading = c.setup.loading;
    let saving = c.setup.saving;
    let nodes = c.setup.nodes.clone();
    let relay = c.setup.relay.clone();
    let installed = c.setup.installed.clone();
    let selected = c.setup.selected_agents.clone();
    let error = c.setup.error.clone();
    let note = c.setup.note.clone();
    let receipt = c.setup.receipt.clone();
    let exported = receipt.as_ref().is_some_and(|r| {
        r.error.is_none()
            && matches!(
                r.status,
                OperationStatus::Verified | OperationStatus::Partial
            )
    });
    let expected_input = c.inputs.setup_expected_ip.clone();
    let inputs = [
        c.inputs.setup_host.clone(),
        c.inputs.setup_port.clone(),
        c.inputs.setup_user.clone(),
        c.inputs.setup_password.clone(),
    ];
    let retry = ctrl.clone();
    let save = ctrl.clone();
    let close = ctrl.clone();
    let advanced = ctrl.clone();
    let next = ctrl.clone();
    let mut card = bento_card(p)
        .id("bettbox-setup-card")
        .w(px(640.))
        .max_w_full()
        .max_h_full()
        .overflow_y_scroll()
        .p(px(20.))
        .gap(px(10.))
        .child(div().text_size(px(19.)).child("设置固定 IP · Bettbox 向导"))
        .child(
            div()
                .text_size(px(12.))
                .text_color(rgb(p.text_secondary))
                .child("机场节点 → 住宅 SOCKS5 → 指定应用 → 导出并加载 → 探测与确认固定 IP"),
        )
        .child(
            div()
                .text_size(px(12.))
                .child("1  选择已有机场节点（用于连接住宅代理）"),
        )
        .child(
            action_button(
                "setup-refresh",
                if loading {
                    "正在读取 Bettbox…"
                } else {
                    "刷新节点 / 重试连接"
                },
                ButtonKind::Secondary,
                !busy,
                p,
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |_, _, _, cx| {
                    retry.update(cx, |c, cx| c.discover_setup(cx));
                }),
            ),
        );
    if !note.is_empty() {
        card = card.child(
            div()
                .text_size(px(11.))
                .text_color(rgb(p.text_secondary))
                .child(note),
        );
    }
    if nodes.is_empty() && !loading {
        card = card.child(
            div()
                .text_size(px(12.))
                .child("尚无可选机场节点。请先启动 Bettbox，导入机场订阅并启用控制接口，再刷新。"),
        );
    }
    for (index, node) in nodes.into_iter().enumerate() {
        let active = node.name == relay;
        let label = format!(
            "{} {}{}",
            if active { "●" } else { "○" },
            node.name,
            node.delay_ms
                .map(|d| format!(" · {d} ms"))
                .unwrap_or_default()
        );
        let select = ctrl.clone();
        card = card.child(
            action_button(
                ("setup-node", index),
                label,
                if active {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Secondary
                },
                !busy,
                p,
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |_, _, _, cx| {
                    select.update(cx, |c, cx| {
                        if !c.setup.saving && !c.setup.loading {
                            c.setup.relay = node.name.clone();
                            c.setup.invalidate_export();
                            cx.notify();
                        }
                    });
                }),
            ),
        );
    }
    card = card.child(
        div()
            .text_size(px(12.))
            .child("2  填写住宅 SOCKS5（保存到槽位 A，其余槽位保留）"),
    );
    if saving {
        card = card.child(div().child("正在加密保存凭证并导出脚本，请稍候…"));
    } else {
        for (label, input) in ["主机 / IP", "端口", "账号", "密码"]
            .into_iter()
            .zip(inputs)
        {
            card = card.child(labeled_field(label, input, p));
        }
    }
    card = card.child(
        div()
            .text_size(px(12.))
            .child("3  勾选需要保护的应用（后续确认时保存守护选择）"),
    );
    for (index, (id, label, _)) in APPS.into_iter().enumerate() {
        let active = selected.iter().any(|a| a == id);
        let present = installed.iter().any(|a| a == id);
        let select = ctrl.clone();
        card = card.child(
            action_button(
                ("setup-app", index),
                format!(
                    "{} {label} · {}",
                    if active { "☑" } else { "☐" },
                    if present {
                        "检测到已安装"
                    } else {
                        "支持，未检测到安装"
                    }
                ),
                ButtonKind::Secondary,
                !busy,
                p,
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |_, _, _, cx| {
                    select.update(cx, |c, cx| {
                        if !c.setup.loading && !c.setup.saving {
                            if c.setup.selected_agents.iter().any(|a| a == id) {
                                c.setup.selected_agents.retain(|a| a != id);
                            } else {
                                c.setup.selected_agents.push(id.into());
                            }
                            c.setup.invalidate_export();
                            cx.notify();
                        }
                    });
                }),
            ),
        );
    }
    if let Some(error) = error {
        card = card.child(
            div()
                .text_size(px(12.))
                .child(format!("操作未完成 · {error}")),
        );
    }
    card = card.child(
        action_button(
            "setup-export",
            if saving {
                "正在保存 / 导出…"
            } else {
                "保存住宅信息并导出增量脚本"
            },
            ButtonKind::Primary,
            !busy,
            p,
        )
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(move |_, _, _, cx| {
                save.update(cx, |c, cx| c.export_setup(cx));
            }),
        ),
    );
    if let Some(receipt) = receipt {
        card = card.child(div().text_size(px(12.)).child(format!(
            "导出回执 · {:?} · {}",
            receipt.status, receipt.verified_scope
        )));
        for item in receipt.items {
            card = card.child(div().text_size(px(11.)).child(format!(
                "{} · {:?} · {}",
                item.name, item.status, item.detail
            )));
        }
        for remaining in receipt.remaining {
            card = card.child(div().text_size(px(11.)).child(remaining));
        }
    }
    if exported {
        card = card.child(labeled_field("供应商提供的住宅固定出口 IP（必填，用于核对探测结果）", expected_input, p))
            .child(div().text_size(px(12.)).child("4  先备份当前脚本。在 Bettbox 脚本页面导入 claudeguard-unified-setup.js，在当前订阅配置中选择该脚本并重新加载，再启用 TUN。脚本会启用规则模式与进程识别，当前脚本选择将被替换。此处仅确认导出，尚未确认 Bettbox 已采用。"))
            .child(div().text_size(px(12.)).child("5  完成加载后继续探测，核对供应商提供的住宅固定 IP，再确认守护。代理出口探测无法单独证明每个应用的实际出口。"))
            .child(action_button("setup-probe", "我已加载并重载 Bettbox，继续探测固定 IP", ButtonKind::Primary, !busy, p)
                .on_mouse_up(MouseButton::Left, cx.listener(move |_, _, _, cx| { next.update(cx, |c, cx| { if c.setup.loading || c.setup.saving { return; } if c.setup.expected_ip.trim().parse::<std::net::IpAddr>().is_err() {
                        c.setup.error = Some("请填写供应商提供的住宅固定出口 IP，格式如 203.0.113.5".into()); cx.notify(); return;
                    }
                    c.setup.open = false; c.open_onboarding_modal(cx); c.setup.use_selection_for_onboarding = true; }); })));
    }
    card = card
        .child(
            action_button(
                "setup-advanced",
                "已有代理配置，进入高级固定 IP 确认",
                ButtonKind::Ghost,
                !busy,
                p,
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |_, _, _, cx| {
                    advanced.update(cx, |c, cx| {
                        if !c.setup.saving && !c.setup.loading {
                            c.setup.open = false;
                            c.setup.use_selection_for_onboarding = false;
                            c.open_onboarding_modal(cx);
                        }
                    });
                }),
            ),
        )
        .child(
            action_button(
                "setup-close",
                "关闭（保留本次输入）",
                ButtonKind::Ghost,
                !saving,
                p,
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |_, _, _, cx| {
                    close.update(cx, |c, cx| {
                        if !c.setup.saving {
                            c.setup.open = false;
                            cx.notify();
                        }
                    });
                }),
            ),
        );
    div()
        .id("bettbox-setup-overlay")
        .absolute()
        .inset_0()
        .occlude()
        .bg(rgba(p.scrim_rgba))
        .flex()
        .items_center()
        .justify_center()
        .p(px(14.))
        .on_mouse_down(MouseButton::Left, |_, _, _| {})
        .child(card)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn valid() -> SetupState {
        SetupState {
            nodes: vec![MihomoNodeInfo {
                name: "机场 A".into(),
                delay_ms: None,
            }],
            relay: "机场 A".into(),
            host: "residential.example".into(),
            port: "1080".into(),
            selected_agents: vec!["claude".into()],
            ..Default::default()
        }
    }
    #[test]
    fn validates_relay_port_host_and_apps() {
        let mut s = valid();
        assert!(s.slot().is_ok());
        s.port = "0".into();
        assert!(s.slot().is_err());
        s.port = "65536".into();
        assert!(s.slot().is_err());
        s.port = "1080".into();
        s.host = "socks5://example".into();
        assert!(s.slot().is_err());
        s.host = "example".into();
        s.relay = "removed".into();
        assert!(s.slot().is_err());
        s.relay = "机场 A".into();
        s.selected_agents.clear();
        assert!(s.slot().is_err());
    }
    #[test]
    fn credentials_preserve_whitespace_and_blank_retains_password() {
        let mut s = valid();
        s.password = " secret ".into();
        assert_eq!(s.slot().unwrap().password.as_deref(), Some(" secret "));
        s.password.clear();
        let slot = s.slot().unwrap();
        assert!(slot.password.is_none());
        assert!(!slot.clear_password);
    }
    #[test]
    fn supplier_ip_must_match_reachable_probe_before_binding() {
        let mut s = valid();
        let mut probe = crate::demo::build_demo_onboarding_probe(true);
        s.expected_ip = "203.0.113.77".into();
        assert!(s.validate_probe(&probe).is_err());
        let result = probe.probe.as_mut().unwrap();
        result.ip = Some(s.expected_ip.clone());
        result.reachable = true;
        assert!(s.validate_probe(&probe).is_ok());
        probe.probe.as_mut().unwrap().reachable = false;
        assert!(s.validate_probe(&probe).is_err());
        s.expected_ip = "invalid".into();
        assert!(s.validate_probe(&probe).is_err());
    }
    #[test]
    fn antigravity_includes_network_helper() {
        let mut s = valid();
        s.selected_agents = vec!["antigravity".into()];
        assert_eq!(
            s.process_names(),
            vec![
                "Antigravity.exe",
                "Antigravity IDE.exe",
                "language_server_windows_x64.exe"
            ]
        );
    }
    #[test]
    fn edits_invalidate_export_and_process_mapping_is_bounded() {
        let mut s = valid();
        s.selected_agents
            .extend(["chatgpt".into(), "unknown".into(), "claude".into()]);
        assert_eq!(
            s.process_names(),
            vec![
                "Claude.exe",
                "ChatGPT.exe",
                "ChatGPT Classic.exe",
                "codex.exe"
            ]
        );
        s.receipt = Some(OperationReceipt::default());
        s.use_selection_for_onboarding = true;
        s.invalidate_export();
        assert!(s.receipt.is_none());
        assert!(!s.use_selection_for_onboarding);
    }
}

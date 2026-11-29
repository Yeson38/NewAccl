use mitsuami::prelude::*;
use crossbeam_channel::unbounded;
use std::thread;
use std::time::Duration;
use std::fs;
use std::sync::atomic::Ordering;
use crate::core::types::{UPLOAD_BYTES, DOWNLOAD_BYTES};

pub enum Command {
    StartProxy,
    StopProxy,
}

pub enum Event {
    Log(String),
    Status(bool),
}

pub fn run_ui() {
    let (cmd_tx, cmd_rx) = unbounded::<Command>();
    let (event_tx, event_rx) = unbounded::<Event>();

    let logs = signal(Vec::<String>::new());
    let is_running = signal(false);
    let current_page = signal("home".to_string()); 
    
    // 流量状态
    let up_speed = signal("0.00 KB/s".to_string());
    let down_speed = signal("0.00 KB/s".to_string());
    let up_chart = signal("".to_string());
    let down_chart = signal("".to_string());

    // 配置状态
    let config_content = signal(String::new());

    thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(crate::core::background::run_background(cmd_rx, event_tx));
    });

    App::new()
        .window("NewAccl", Size::new(850.0, 600.0), move || {
            
            let logs_local = logs.clone();
            let is_running_local = is_running.clone();
            let up_speed_local = up_speed.clone();
            let down_speed_local = down_speed.clone();
            let up_chart_local = up_chart.clone();
            let down_chart_local = down_chart.clone();

            // 后台定时刷新任务（日志 & 流量）
            spawn_local(async move {
                let mut last_up = 0;
                let mut last_down = 0;
                loop {
                    sleep(Duration::from_millis(500)).await;
                    
                    // 处理日志
                    while let Ok(event) = event_rx.try_recv() {
                        match event {
                            Event::Log(msg) => {
                                logs_local.update(|l| {
                                    l.push(format!("> {}", msg));
                                    if l.len() > 100 { l.remove(0); }
                                });
                            }
                            Event::Status(status) => {
                                is_running_local.set(status);
                            }
                        }
                    }

                    // 计算流量速度 (每 500ms)
                    let current_up = UPLOAD_BYTES.load(Ordering::Relaxed);
                    let current_down = DOWNLOAD_BYTES.load(Ordering::Relaxed);
                    
                    let up_diff = current_up.saturating_sub(last_up) * 2; // 乘 2 转为每秒
                    let down_diff = current_down.saturating_sub(last_down) * 2;
                    
                    last_up = current_up;
                    last_down = current_down;

                    up_speed_local.set(format!("{:.2} KB/s", up_diff as f64 / 1024.0));
                    down_speed_local.set(format!("{:.2} KB/s", down_diff as f64 / 1024.0));
                    
                    // 极简流量柱状图
                    let up_bar = "|".repeat((up_diff / 1024).min(50) as usize);
                    let down_bar = "|".repeat((down_diff / 1024).min(50) as usize);
                    up_chart_local.set(up_bar);
                    down_chart_local.set(down_bar);
                }
            });

            let cmd_start = cmd_tx.clone();
            let cmd_stop = cmd_tx.clone();
            
            let page_sig = current_page.clone();
            let page_nav = current_page.clone();
            
            let running_home = is_running.clone();

            view! {
                <Row gap=Spacing::None padding=Spacing::None>
                    
                    // ================= 侧边栏导航 =================
                    // 移除所有 emoji，仅用文本和间距
                    <Column gap=Spacing::Sm padding=Spacing::Lg background=Color::Rgb(240, 240, 240)> 
                        <Column gap=Spacing::Xs>
                            <Text text_style=TextStyle::Title>"NewAccl"</Text>
                            <Text text_style=TextStyle::Caption>"Network Accelerator"</Text>
                        </Column>
                        
                        <Column gap=Spacing::Xs margin_top=Spacing::Lg>
                            <Button @click=move || page_nav.set("home".to_string())>" 首页"</Button>
                            <Button @click={
                                let p = page_nav.clone();
                                move || p.set("config".to_string())
                            }>" 配置"</Button>
                            <Button @click={
                                let p = page_nav.clone();
                                move || p.set("logs".to_string())
                            }>" 日志"</Button>
                            <Button @click={
                                let p = page_nav.clone();
                                move || p.set("traffic".to_string())
                            }>" 流量"</Button>
                            <Button @click={
                                let p = page_nav.clone();
                                move || p.set("settings".to_string())
                            }>" 设置"</Button>
                            <Button @click={
                                let p = page_nav.clone();
                                move || p.set("about".to_string())
                            }>" 关于"</Button>
                        </Column>
                    </Column>

                    // ================= 主内容区 =================
                    <Column gap=Spacing::Lg padding=Spacing::Xl>
                        
                        // ---------------- 首页 ----------------
                        <Show when=move || page_sig.get() == "home">
                            <Column gap=Spacing::Xl margin_top=Spacing::Xl>
                                <Text text_style=TextStyle::Title>"控制面板"</Text>
                                <Column gap=Spacing::Md>
                                    <Text text_style=TextStyle::Body>
                                        { move || if running_home.get() { "状态: 运行中" } else { "状态: 已停止" } }
                                    </Text>
                                    <Row gap=Spacing::Lg>
                                        <Button @click={
                                            let c = cmd_start.clone();
                                            move || { let _ = c.send(Command::StartProxy); }
                                        }>"启动系统代理"</Button>
                                        <Button @click={
                                            let c = cmd_stop.clone();
                                            move || { let _ = c.send(Command::StopProxy); }
                                        }>"停止代理"</Button>
                                    </Row>
                                </Column>
                            </Column>
                        </Show>

                        // ---------------- 配置页 ----------------
                        <Show when=move || current_page.get() == "config">
                            <Column gap=Spacing::Md height=500.0>
                                <Row gap=Spacing::Md>
                                    <Text text_style=TextStyle::Title>"config.json"</Text>
                                    <Button @click=move || {
                                        if let Ok(text) = fs::read_to_string("config.json") {
                                            config_content.set(text);
                                        }
                                    }>"刷新读取"</Button>
                                    <Button @click=move || {
                                        let _ = fs::write("config.json", config_content.get());
                                    }>"保存文件"</Button>
                                </Row>
                                // 老实搞个代码框（深色背景，等宽文本的滚动区）
                                <ScrollView height=400.0>
                                    <Container background=Color::Rgb(40, 44, 52) padding=Spacing::Md>
                                        <Text text_style=TextStyle::Code>
                                            { move || config_content.get() }
                                        </Text>
                                    </Container>
                                </ScrollView>
                            </Column>
                        </Show>

                        // ---------------- 日志页 ----------------
                        <Show when=move || current_page.get() == "logs">
                            <Column gap=Spacing::Md height=500.0>
                                <Text text_style=TextStyle::Title>"实时运行日志"</Text>
                                // 老实的日志框
                                <ScrollView height=450.0>
                                    <Container background=Color::Rgb(30, 30, 30) padding=Spacing::Md>
                                        <Text text_style=TextStyle::Code color=Color::Rgb(200, 200, 200)>
                                            { move || logs.get().join("\n") }
                                        </Text>
                                    </Container>
                                </ScrollView>
                            </Column>
                        </Show>

                        // ---------------- 流量页 ----------------
                        <Show when=move || current_page.get() == "traffic">
                            <Column gap=Spacing::Xl>
                                <Text text_style=TextStyle::Title>"网络流量监控"</Text>
                                <Row gap=Spacing::Xxl>
                                    <Column gap=Spacing::Sm>
                                        <Text text_style=TextStyle::Body>"上传速度"</Text>
                                        <Text text_style=TextStyle::Title color=Color::Rgb(0, 120, 212)>
                                            { move || up_speed.get() }
                                        </Text>
                                    </Column>
                                    <Column gap=Spacing::Sm>
                                        <Text text_style=TextStyle::Body>"下载速度"</Text>
                                        <Text text_style=TextStyle::Title color=Color::Rgb(0, 150, 136)>
                                            { move || down_speed.get() }
                                        </Text>
                                    </Column>
                                </Row>
                                // 极简文本图表
                                <Column gap=Spacing::Md margin_top=Spacing::Lg>
                                    <Text text_style=TextStyle::Caption>"上行趋势 (|)"</Text>
                                    <Text text_style=TextStyle::Code color=Color::Rgb(0, 120, 212)>
                                        { move || up_chart.get() }
                                    </Text>
                                    <Text text_style=TextStyle::Caption>"下行趋势 (|)"</Text>
                                    <Text text_style=TextStyle::Code color=Color::Rgb(0, 150, 136)>
                                        { move || down_chart.get() }
                                    </Text>
                                </Column>
                            </Column>
                        </Show>

                        // ---------------- 设置页 ----------------
                        <Show when=move || current_page.get() == "settings">
                            <Column gap=Spacing::Lg>
                                <Text text_style=TextStyle::Title>"系统设置"</Text>
                                <Container background=Color::Rgb(250, 250, 250) padding=Spacing::Lg>
                                    <Column gap=Spacing::Md>
                                        <Text text_style=TextStyle::Body>"监听端口: 8443 (需重启)"</Text>
                                        <Text text_style=TextStyle::Body>"启动时接管系统代理: 开启"</Text>
                                        <Text text_style=TextStyle::Body>"静默启动: 关闭"</Text>
                                    </Column>
                                </Container>
                            </Column>
                        </Show>

                        // ---------------- 关于页 ----------------
                        <Show when=move || current_page.get() == "about">
                            <Column gap=Spacing::Lg>
                                <Text text_style=TextStyle::Title>"关于 NewAccl"</Text>
                                <Text text_style=TextStyle::Body>"基于 hakimi 与 Watt Toolkit 思想融构的开源加速器。"</Text>
                                <Text text_style=TextStyle::Body>"核心引擎: Rust + Tokio + Hyper + Mitsuami (原生 UI)"</Text>
                                <Text text_style=TextStyle::Caption>"License: MIT"</Text>
                            </Column>
                        </Show>

                    </Column>
                </Row>
            }
        })
        .run();
}
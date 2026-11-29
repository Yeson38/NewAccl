use mitsuami::prelude::*;
use crossbeam_channel::unbounded;
use std::thread;
use std::time::Duration;
use std::fs;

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

    thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(crate::core::background::run_background(cmd_rx, event_tx));
    });

    App::new()
        .window("NewAccl 加速器", Size::new(800.0, 600.0), move || {
            
            let logs_local = logs.clone();
            let is_running_local = is_running.clone();
            spawn_local(async move {
                loop {
                    sleep(Duration::from_millis(200)).await;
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
                }
            });

            let cmd_tx_start = cmd_tx.clone();
            let cmd_tx_stop = cmd_tx.clone();
            
            // Clone for each page
            let page_sig = current_page.clone();
            let page_sig_nav = current_page.clone();
            
            // Signals for Home page
            let running_sig_home = is_running.clone();
            let cmd_home_start = cmd_tx_start.clone();
            let cmd_home_stop = cmd_tx_stop.clone();

            // Signals for Logs page
            let logs_sig = logs.clone();

            // Signals for Config page
            let config_content = signal(String::new());
            spawn_local({
                let config = config_content.clone();
                async move {
                    if let Ok(content) = fs::read_to_string("config.json") {
                        config.set(content);
                    } else {
                        config.set("未找到 config.json".to_string());
                    }
                }
            });

            view! {
                <Row gap=Spacing::None padding=Spacing::None>
                    
                    // ================= 左侧导航栏 =================
                    <Column gap=Spacing::Sm padding=Spacing::Lg>
                        <Text text_style=TextStyle::Title>"NewAccl"</Text>
                        <Text text_style=TextStyle::Caption>"v0.1.0"</Text>
                        
                        <Button @click=move || page_sig_nav.set("home".to_string())>"🏠 首页"</Button>
                        <Button @click={
                            let page = page_sig_nav.clone();
                            move || page.set("config".to_string())
                        }>"⚙️ 配置"</Button>
                        <Button @click={
                            let page = page_sig_nav.clone();
                            move || page.set("logs".to_string())
                        }>"📋 日志"</Button>
                        <Button @click={
                            let page = page_sig_nav.clone();
                            move || page.set("traffic".to_string())
                        }>"📈 流量"</Button>
                        <Button @click={
                            let page = page_sig_nav.clone();
                            move || page.set("settings".to_string())
                        }>"🔧 设置"</Button>
                    </Column>

                    // ================= 右侧内容区（动态显示） =================
                    <Column gap=Spacing::Lg padding=Spacing::Xl>
                        <Show when=move || page_sig.get() == "home">
                            <Column gap=Spacing::Xl>
                                <Text text_style=TextStyle::Title>"首页控制面板"</Text>
                                <Text text_style=TextStyle::Body>
                                    { move || if running_sig_home.get() { "● 运行中".to_string() } else { "○ 已停止".to_string() } }
                                </Text>
                                <Row gap=Spacing::Lg>
                                    <Button @click={
                                        let cmd = cmd_home_start.clone();
                                        move || { let _ = cmd.send(Command::StartProxy); }
                                    }>"🚀 启动代理"</Button>
                                    <Button @click={
                                        let cmd = cmd_home_stop.clone();
                                        move || { let _ = cmd.send(Command::StopProxy); }
                                    }>"🛑 停止代理"</Button>
                                </Row>
                            </Column>
                        </Show>

                        <Show when=move || current_page.get() == "config">
                            <Column gap=Spacing::Md>
                                <Text text_style=TextStyle::Title>"配置管理"</Text>
                                <ScrollView max_height=400.0>
                                    <Text text_style=TextStyle::Caption>
                                        { move || config_content.get() }
                                    </Text>
                                </ScrollView>
                            </Column>
                        </Show>

                        <Show when=move || current_page.get() == "logs">
                            <Column gap=Spacing::Md>
                                <Text text_style=TextStyle::Title>"实时运行日志"</Text>
                                <ScrollView max_height=450.0>
                                    <Text text_style=TextStyle::Caption>
                                        { move || logs_sig.get().join("\n") }
                                    </Text>
                                </ScrollView>
                            </Column>
                        </Show>

                        <Show when=move || current_page.get() == "traffic">
                            <Column gap=Spacing::Md>
                                <Text text_style=TextStyle::Title>"网络流量统计"</Text>
                                <Row gap=Spacing::Xl>
                                    <Column>
                                        <Text text_style=TextStyle::Caption>"上传速度"</Text>
                                        <Text text_style=TextStyle::Title>"0.00 KB/s"</Text>
                                    </Column>
                                    <Column>
                                        <Text text_style=TextStyle::Caption>"下载速度"</Text>
                                        <Text text_style=TextStyle::Title>"0.00 KB/s"</Text>
                                    </Column>
                                </Row>
                            </Column>
                        </Show>

                        <Show when=move || current_page.get() == "settings">
                            <Column gap=Spacing::Md>
                                <Text text_style=TextStyle::Title>"系统设置"</Text>
                                <Text text_style=TextStyle::Body>"1. 端口设置: 8443"</Text>
                                <Text text_style=TextStyle::Body>"2. 代理模式: HTTP Tunnel / IP优选"</Text>
                            </Column>
                        </Show>
                    </Column>
                </Row>
            }
        })
        .run();
}
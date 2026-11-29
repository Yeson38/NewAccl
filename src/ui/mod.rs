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

    // 全局响应式状态
    let logs = signal(Vec::<String>::new());
    let is_running = signal(false);
    let current_page = signal("home".to_string()); // 当前页面状态

    // 后台 Tokio 运行时
    thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(crate::core::background::run_background(cmd_rx, event_tx));
    });

    // UI 主循环
    App::new()
        .window("NewAccl 加速器", Size::new(800.0, 600.0), move || {
            
            // 1. 轮询 Channel 更新 Signal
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

            // 用于生成侧边栏按钮的辅助闭包
            let nav_button = |label: &str, page: &str, current_page: Signal<String>| {
                let page_str = page.to_string();
                let is_active = move || current_page.get() == page_str;
                view! {
                    <Button @click=move || current_page.set(page.to_string())>
                        { label.to_string() }
                    </Button>
                }
            };

            let cmd_tx_start = cmd_tx.clone();
            let cmd_tx_stop = cmd_tx.clone();
            
            // 信号克隆，供不同的视图使用
            let page_sig = current_page.clone();
            let logs_sig = logs.clone();
            let running_sig = is_running.clone();
            let running_sig_home = is_running.clone();

            view! {
                <Row gap=Spacing::None padding=Spacing::None>
                    
                    // ================= 左侧导航栏 =================
                    <Column gap=Spacing::Sm padding=Spacing::Lg background=Color::rgba(30, 30, 30, 255)>
                        <Text text_style=TextStyle::Title>"NewAccl"</Text>
                        <Text text_style=TextStyle::Caption>"v0.1.0"</Text>
                        
                        <Button @click=move || page_sig.set("home".to_string())>"🏠 首页"</Button>
                        <Button @click=move || page_sig.set("config".to_string())>"⚙️ 配置"</Button>
                        <Button @click=move || page_sig.set("logs".to_string())>"📋 日志"</Button>
                        <Button @click=move || page_sig.set("traffic".to_string())>"📈 流量"</Button>
                        <Button @click=move || page_sig.set("settings".to_string())>"🔧 设置"</Button>
                    </Column>

                    // ================= 右侧内容区 =================
                    <Column flex=1.0 gap=Spacing::Lg padding=Spacing::Xl>
                        { move || {
                            match current_page.get().as_str() {
                                "home" => view! {
                                    <Column gap=Spacing::Xl>
                                        <Text text_style=TextStyle::Title>"首页控制面板"</Text>
                                        <Row gap=Spacing::Md>
                                            <Text text_style=TextStyle::Body>
                                                { move || if running_sig_home.get() { "● 运行中" } else { "○ 已停止" } }
                                            </Text>
                                        </Row>
                                        <Row gap=Spacing::Lg>
                                            <Button @click={
                                                let cmd = cmd_tx_start.clone();
                                                move || { let _ = cmd.send(Command::StartProxy); }
                                            }>"🚀 启动代理"</Button>
                                            
                                            <Button @click={
                                                let cmd = cmd_tx_stop.clone();
                                                move || { let _ = cmd.send(Command::StopProxy); }
                                            }>"🛑 停止代理"</Button>
                                        </Row>
                                    </Column>
                                }.into(),

                                "config" => view! {
                                    <Column gap=Spacing::Md>
                                        <Text text_style=TextStyle::Title>"配置管理"</Text>
                                        <Text text_style=TextStyle::Body>"当前配置文件 (config.json)："</Text>
                                        <ScrollView max_height=400.0>
                                            <Text text_style=TextStyle::Caption>
                                                { fs::read_to_string("config.json").unwrap_or_else(|_| "未找到 config.json".to_string()) }
                                            </Text>
                                        </ScrollView>
                                        <Button>"重新加载配置 (开发中)"</Button>
                                    </Column>
                                }.into(),

                                "logs" => view! {
                                    <Column gap=Spacing::Md>
                                        <Text text_style=TextStyle::Title>"实时运行日志"</Text>
                                        <ScrollView max_height=450.0>
                                            <Text text_style=TextStyle::Caption>
                                                { move || logs_sig.get().join("\n") }
                                            </Text>
                                        </ScrollView>
                                    </Column>
                                }.into(),

                                "traffic" => view! {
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
                                        <Text text_style=TextStyle::Body>"提示：流量统计功能需要底层代理重写 copy_bidirectional 逻辑，目前暂未接入。"</Text>
                                    </Column>
                                }.into(),

                                "settings" => view! {
                                    <Column gap=Spacing::Md>
                                        <Text text_style=TextStyle::Title>"系统设置"</Text>
                                        <Text text_style=TextStyle::Body>"1. 端口设置: 8443 (暂不支持修改)"</Text>
                                        <Text text_style=TextStyle::Body>"2. 代理模式: HTTP Tunnel / IP优选"</Text>
                                        <Text text_style=TextStyle::Body>"3. 证书状态: 已生成 (ca.crt)"</Text>
                                    </Column>
                                }.into(),

                                _ => view! {
                                    <Text text_style=TextStyle::Title>"404 Not Found"</Text>
                                }.into()
                            }
                        } }
                    </Column>
                </Row>
            }
        })
        .run();
}
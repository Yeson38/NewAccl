use mitsuami::prelude::*;
use crossbeam_channel::unbounded;
use std::thread;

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

    // 1. 在闭包外部创建 Signal，保持全局响应式状态
    let logs = signal(Vec::<String>::new());
    let is_running = signal(false);

    // 2. 启动后台 Tokio 运行时，处理代理逻辑
    thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(crate::core::background::run_background(cmd_rx, event_tx));
    });

    // 3. 启动后台事件监听线程，专责更新 Signal
    let logs_clone = logs.clone();
    let is_running_clone = is_running.clone();
    thread::spawn(move || {
        while let Ok(event) = event_rx.recv() {
            match event {
                Event::Log(msg) => {
                    logs_clone.update(|l| {
                        l.push(format!("> {}", msg));
                        if l.len() > 100 { l.remove(0); }
                    });
                }
                Event::Status(status) => {
                    is_running_clone.set(status);
                }
            }
        }
    });

    // 4. UI 主循环
    App::new()
        .window("NewAccl 加速器", Size::new(650.0, 500.0), move || {
            let cmd_tx_start = cmd_tx.clone();
            let cmd_tx_stop = cmd_tx.clone();

            // 通过闭包读取 Signal，建立依赖追踪
            // 只要 logs 或 is_running 发生变化，UI 就会自动重绘
            let current_logs = move || logs.get().join("\n");
            let status_text = move || {
                if is_running.get() {
                    "● 运行中 (已接管系统代理)".to_string()
                } else {
                    "○ 已停止".to_string()
                }
            };

            view! {
                <Column gap=Spacing::Lg padding=Spacing::Xl>
                    <Row gap=Spacing::Md>
                        <Text text_style=TextStyle::Title>"NewAccl"</Text>
                        <Text text_style=TextStyle::Body>
                            { status_text }
                        </Text>
                    </Row>

                    <Row gap=Spacing::Md>
                        <Button @click=move || {
                            let _ = cmd_tx_start.send(Command::StartProxy);
                        }>"启动代理"</Button>
                        
                        <Button @click=move || {
                            let _ = cmd_tx_stop.send(Command::StopProxy);
                        }>"停止代理"</Button>
                    </Row>

                    <Text text_style=TextStyle::Caption>
                        "提示：启动后程序会自动接管 Windows 系统代理。"
                    </Text>

                    <Text text_style=TextStyle::Title>"实时日志"</Text>
                    <ScrollView max_height=300.0>
                        <Text text_style=TextStyle::Body>
                            { current_logs }
                        </Text>
                    </ScrollView>
                </Column>
            }
        })
        .run();
}
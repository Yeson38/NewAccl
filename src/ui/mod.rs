use mitsuami::prelude::*;
use crossbeam_channel::unbounded;
use std::thread;
use std::time::Duration;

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

    // 后台 Tokio 运行时：只负责跑代理核心，不碰 UI
    thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(crate::core::background::run_background(cmd_rx, event_tx));
    });

    // 把 Signal 和 channel 移到 UI 闭包内部
    App::new()
        .window("NewAccl 加速器", Size::new(650.0, 500.0), move || {
            // 1. 使用 mitsuami 内置的 spawn_local 在 UI 线程上轮询 channel
            // 这是官方在测试中验证的标准做法（见 commit 8d1248c 的测试用例）
            let logs_local = logs.clone();
            let is_running_local = is_running.clone();
            spawn_local(async move {
                loop {
                    // 使用 sleep 让出控制权，避免阻塞 UI 渲染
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

            view! {
                <Column gap=Spacing::Lg padding=Spacing::Xl>
                    <Row gap=Spacing::Md>
                        <Text text_style=TextStyle::Title>"NewAccl"</Text>
                        <Text text_style=TextStyle::Body>
                            // 用闭包包裹，确保 Signal 变化时 UI 能追踪到
                            { move || if is_running.get() {
                                "● 运行中 (已接管系统代理)".to_string()
                            } else {
                                "○ 已停止".to_string()
                            } }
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
                            { move || logs.get().join("\n") }
                        </Text>
                    </ScrollView>
                </Column>
            }
        })
        .run();
}
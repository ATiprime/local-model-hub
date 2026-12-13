# 本地模型中心 Local Model Hub 1.1

一个纯本地、完全离线的 AI 工作台启动器：文本对话 / 图片生成 / 视频生成三合一，**不依赖 WebView2（Edge 内核）**，用 Rust + egui 直接绘制界面，编译后是单文件 exe。

![文本页](docs/screenshots/chat-4b.png)

## 特性

- **三标签页**：文本（llama.cpp）、图片（stable-diffusion.cpp）、视频（Wan 2.2 TI2V）
- **模型切换**：文本侧可切 Llama 3.1 8B abliterated / Qwen3 4B abliterated，切换时自动停掉旧服务
- **逐字流式输出**：走 SSE（`stream: true`），边生成边渲染，末尾有闪烁光标与「已输出 N 字」计数，不必等整段生成完
- **流式渐亮**：真正逐字浮现——每 40 ms 放出一个字，新字由暗（#585C68）渐变到正常色，前一个字彻底亮起才出下一个；侧栏可关掉（关掉后 CPU 与 1.1 持平）
- **轻量 Markdown**：`**强调**` 用微软雅黑 Bold 真粗体渲染；管道表格（`| a | b |`）渲染成带表头底色与斑马纹的表格
- **等待进度**：区分「加载权重」与「正在推理」两个阶段，显示已用时间与不确定进度条
- **思考抑制**：Qwen3 走 `--jinja` + `enable_thinking=false`，直接给答案而不是先长篇思考
- **资源占用面板**：每 2 秒扫描 sd-server / llama-server / sd-cli / local-painter / local-video 的进程数与内存
- **一键清理**：「清理图片+文本」「清理全部残留」（后者连 `frames_*` 临时帧目录一起删）
- **风险判定**：综合电源（插电/电池）、可用内存、CPU 占用、帧数、步数、量化档位，给出低/中/高风险；高风险时按钮锁定，需勾选忽略才放行
- **极简矢量图标**：导航、状态栏、窗口与任务栏图标全部是代码绘制的线性图标，不依赖字体文件

![视频页](docs/screenshots/video-risk.png)

## 环境要求

- Windows 10/11 x64
- 支持 Vulkan 的 GPU（本项目在 Radeon 780M 核显 + 30 GB 共享内存上调试通过；无独显也能跑）
- 可选：`C:\Windows\Fonts\simhei.ttf`（用于中文渲染，缺失时回退内置字体）

## 编译

```powershell
# 需要 Rust 1.85+（edition 2024）
cd LocalHub
cargo build --release
# 产物：target\release\local-hub.exe（约 8.3 MB）
```

依赖钉在 `eframe = "0.31"`。0.38 起 `SidePanel`、`Frame::new()`、`ctx.set_style` 等 API 有大改，直接升级会编译不过。

### 图标与版本信息

exe 的文件图标与属性不依赖额外 crate：先把资源编译成 `.res`，再由 `build.rs` 的 `cargo:rustc-link-arg` 交给链接器。

```powershell
# 1) 生成多尺寸图标（16/24/32/48/64/128/256）
python assets\make_icon.py
# 2) 编译资源（需要 rc.exe，Windows SDK 自带）
cd assets; rc /nologo /fo app.res app.rc; cd ..
# 3) 正常编译，图标与版本信息会一起进 exe
cargo build --release
```

`app.rc` 同时声明 VERSIONINFO：文件说明「本地模型中心 Local Model Hub」、版本 1.0.0.0、许可 MIT。

## 目录与端口约定

程序本身不包含模型，按以下路径读取（可在 `src/main.rs` 顶部的常量里改）：

| 用途 | 路径 |
|---|---|
| 文本 exe | `D:\models\llama.cpp\llama-b*-vulkan-x64\llama-server.exe` |
| 图片 exe | `D:\models\sd.cpp\sd-master-*-vulkan-x64\sd-server.exe` / `sd-cli.exe` |
| 文本模型 | `D:\models\Llama-3.1-8B-abliterated\...Q4_K_M.gguf`、`D:\models\Qwen3-4B-abliterated\...` |
| 图片模型 | `D:\models\sd-models\sd_turbo-f16-q8_0.gguf` |
| 视频模型 | `D:\models\wan22\Wan2.2-TI2V-5B-Q4_K_M.gguf` + `VAE\Wan2.2_VAE.safetensors` + `umt5\umt5-xxl-encoder-Q4_K_M.gguf` |
| 输出目录 | `D:\models\sd-out` |

端口：文本 `8080`（`/v1/chat/completions`）、图片 `8081`（`/sdapi/v1/txt2img`）。

## 测试钩子

启动前设置环境变量即可自动验证：

- `HUB_TAB=text|image|video`：首屏停在哪一页
- `HUB_TEST_TEXT=1`：启动后自动发一条消息，用于验证加载进度与对话链路
- `HUB_TEST=1`：图片页自动出图（视频页会自动压到 6 帧 8 步并先清理残留）
- `HUB_TEXT_MODEL=0|1`：默认选中的文本模型序号

## 已知问题

- Wan 2.2 在 640×480 会触发 `0x119 VIDEO_SCHEDULER_INTERNAL_ERROR` 蓝屏，480×320 安全；电池供电 + 多模型共存时更容易崩，跑视频前先清理其它模型。
- 放宽 TDR 需要管理员执行：`reg add "HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers" /v TdrDelay /t REG_DWORD /d 10 /f`
- 4B 及更小的 Qwen3 权重必须带 `--jinja`，否则模板错乱会输出乱码或空内容。

## 许可

MIT

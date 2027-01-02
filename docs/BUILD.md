# 构建与测试

通过 rustup 使用 [项目工具链](../rust-toolchain.toml)，构建脚本需要 Python 3.11 或更高版本。Apple Silicon Mac 需要 macOS 15 起和完整 Xcode。Windows 11 x64 需要 Rust MSVC 工具链、Visual Studio C++ 桌面工具、Windows SDK 及 C++/WinRT 头文件。若 SDK 安装在非标准位置，可设置 SHUNYING_RC 指向 rc.exe。Windows 下把 python3 换成 python。

## Linux x86_64

支持 GNOME、KDE Plasma 的 Wayland 会话。以 Arch Linux 为例，构建需要 base-devel、rustup、Python 3.11+、GTK 3、libportal 0.11+、libpipewire、libpulse 和 libx11。建议安装中文字体如 noto-fonts-cjk

~~~sh
sudo pacman -S --needed base-devel rustup python gtk3 libportal libpipewire libpulse libx11 xorg-xwayland xdg-desktop-portal pipewire wireplumber
~~~

GNOME 使用 xdg-desktop-portal-gnome，快捷键授权需要 gnome-control-center 提供的服务。Plasma 使用 xdg-desktop-portal-kde。要录屏请安装 ffmpeg，录音需要 PulseAudio 或 pipewire-pulse。系统文字识别可安装 tesseract、tesseract-data-chi_sim 和 tesseract-data-eng，或选择应用内的离线识别

精简 GNOME 桌面若缺少全局快捷键授权窗口，可单独使用发行版 gnome-control-center 包的原版 `gnome-control-center-global-shortcuts-provider`，仅在可信来源核验后将它装到 `~/.local/lib/shunying-gnome/`。存在系统服务时使用系统服务。这个可选的本机组件不会打进应用包，升级 GNOME 时需要一并检查兼容性

## 编译与检查

在工程根目录运行。首次构建需要访问 crates.io，依赖已缓存时可为 Python 脚本加上 `--offline`。

~~~sh
rustup toolchain install --no-self-update
rustc --version
cargo --version
python3 tools/build.py
python3 tools/build.py --test
cargo fmt --all --check
cargo clippy --release --locked --features installed --all-targets -- -D warnings
~~~

构建脚本默认启用 `installed`，使用 `Cargo.lock`。可执行文件在 `target/candidate/release` 下，启动命令见[项目首页](../README.md)。无需旧应用、参考仓库、私人证书或发布账号。

## 隔离测试

用 python3 tools/build.py --preview 或 python3 tools/package.py --preview 构建实验版，默认截图键 Ctrl+Alt+Shift+D，录屏键 Ctrl+Alt+Shift+E。实验版使用 SHUNYING_LAB_HOME 覆盖默认数据目录，日常版可用 SHUNYING_HOME。每个测试进程用独立空目录。相同快捷键不能同时注册。除非专门测试系统集成，保持登录启动关闭。

用 python3 tools/build.py --test --media target/media-tests 运行包含外部 FFmpeg 的样片测试。Windows 默认跳过会操作系统剪贴板的测试，仅在独立的空白测试会话中执行。用 --chart test.jpg 生成 20 档测试图，用 --levels test.jpg 检查亮度级别，用 --inspect test.jpg 检查尺寸和亮度范围。录屏验证应另用真实桌面和动态内容，记录实际捕获的不同帧数。

用 `--scan 图片路径` 在本机识别条形码和二维码。每行输出格式名和识别内容，以制表符分隔，控制字符使用转义表示。命令输出可能包含私密信息，设置 SHUNYING_REPORT 时会写入对应文件

## 依赖与声明

每次更新瞬影，先在联网环境运行 `python3 tools/check_versions.py`。对照检查结果更新工具链、直接依赖、构建依赖与工作流。选用最新稳定版，跨主版本时迁移相关接口。检查脚本用于维护，普通构建不需要联网查版本

在 `rust-toolchain.toml` 指定稳定版的完整版本号，更新 `Cargo.toml` 的 Rust 版本要求。使用同一工具链附带的 Cargo、Clippy 和 rustfmt。将直接依赖的版本要求更新到最新稳定版，保留必要的功能开关。运行 `cargo update` 把间接依赖升到上游约束允许的最高版本，核对剩余的版本限制并提交锁文件。工作流的第三方操作使用最新稳定发布对应的完整提交号

~~~sh
cargo fetch --locked --target aarch64-apple-darwin --target x86_64-pc-windows-msvc --target x86_64-unknown-linux-gnu
python3 tools/notices.py --check
~~~

变更依赖后，复核 licenses/reviewed.json 与包内授权文件，执行 python3 tools/notices.py，再核对差异。来源复核的历史参考包仅供维护者运行 tools/audit.py。

## 导出源码

~~~sh
python3 tools/package.py --source --out target/source
~~~

脚本按 [tools/source-files.txt](../tools/source-files.txt) 中的清单生成源码 ZIP 和 SHA-256 校验文件。请先审阅新增文件再加入清单。验证时可在空目录解压，重新执行编译、测试和声明检查。

## 可选的本地应用打包

在目标桌面执行以下命令可生成本地应用包

~~~sh
python3 tools/package.py --out target/local
~~~

脚本只在本地生成文件，遇到同名输出会停止。Mac 应用使用临时签名，默认标识为 dev.shunying.desktop。Windows 程序包含版本信息。若自行分发构建产物，请先查看[分发说明](CANDIDATE.md#自行分发构建产物)。

Linux 下将 ZIP 解压到空目录，在该目录内执行 `sh install.sh`。程序装到 `~/.local/lib/shunying`，可执行入口是 `~/.local/bin/shunying`，桌面文件位于用户应用目录。升级前从面板退出正在运行的版本。安装脚本保留上次安装的程序目录，不复制配置、截图或权限凭据

在已登录的 Wayland 桌面进行交互测试。检查首次选择屏幕、拒绝授权、恢复上次选择、截图保存、贴图、录屏和快捷键重启恢复。可用 `SHUNYING_NATIVE_WAYLAND=1` 试验纯 Wayland 窗口，窗口定位、吸附和置顶行为取决于桌面，不作为正式配置。独立测试使用临时配置，也要隔离桌面会话以免改变日常的快捷键授权

# 瞬影 Shunying · HDR 截图与录屏

瞬影是一款用 Rust 和 CPUI 开发的 macOS、Windows 与 Linux 桌面工具。截取 HDR 画面、标注细节，再把图片贴回原处，或保存为可在普通屏幕上查看的 Ultra HDR JPEG。

**0.8.2 仅提供源码。** 请在目标系统上构建运行。仓库不提供预编译安装包

[操作指南](docs/DAILY.md) · [构建与测试](docs/BUILD.md) · [版本说明](docs/CANDIDATE.md) · [隐私说明](PRIVACY.md)

## 可以做什么

- **截图与贴图**　拖框或单击窗口和控件，滚轮切换范围。贴图保留原位置与像素大小，可缩放、调整透明度或开启鼠标穿透。
- **滚动截图**　向上、下、左、右或斜向滚动拼接。细框标出采集范围，完成后可编辑、复制、保存或贴图。
- **标注与识字**　用高亮突出局部，添加箭头、折线、文字或水印，支持原图取色、调色盘、颜色收藏和最近使用，单独调整标注的 HDR 亮度。支持系统文字识别、自选离线模型及外部识别程序。
- **扫码**　框选后点「扫码」或按 Q，可在本机识别二维码和条形码，逐个查看或全部复制。长图、贴图和历史也支持扫码
- **录屏**　框选区域或全屏录制。MP4 可分别录入系统声音和麦克风，帧率最高可设为 60 fps。也可录制无声 GIF 或 HDR AVIF 动图。

截图默认保留高光，可选 Ultra HDR JPEG 或 16 位 PQ PNG。实际显示效果取决于原始画面、显示器和查看器。复制默认提供 JPG 文件，也可在「截图与保存」中选择「JPG 文件 + PNG 图像」。分享时建议发送原文件，避免聊天软件压缩后丢失高光

## 从源码运行

在仓库根目录执行以下命令。使用 rustup 安装 [项目工具链](rust-toolchain.toml)，构建脚本需要 Python 3.11 或更新版本。首次构建时 Cargo 会下载锁定的依赖。

### macOS

适用于 Apple Silicon Mac，需要 macOS 15 或更高版本及完整 Xcode。

```sh
python3 tools/build.py
./target/candidate/release/shunying
```

### Windows

适用于 Windows 11 x64，需要 Rust MSVC 工具链、Visual Studio C++ 桌面开发工具和 Windows SDK。

```powershell
python tools/build.py
.\target\candidate\release\shunying.exe
```

首次截图或录屏时，按系统提示授予相应权限。录屏还需要本机安装 FFmpeg。新配置默认关闭截图历史、系统声音和麦克风。已有其他版本运行时，可使用[隔离测试配置](docs/BUILD.md#隔离测试)，避免快捷键冲突。

### Linux

面向 x86_64 上的 GNOME 和 KDE Plasma Wayland 会话，优先支持 Arch Linux。按[Linux 依赖说明](docs/BUILD.md#linux-x86_64)准备桌面服务与编译环境

~~~sh
python3 tools/build.py
./target/candidate/release/shunying --panel
~~~

建议[安装本地应用包](docs/BUILD.md#可选的本地应用打包)后再设置全局快捷键，让桌面识别应用。首次截图在系统窗口中选择一块屏幕。画面通过 PipeWire 获取，选区、工具栏和原位贴图使用 XWayland。Linux 暂用 SDR 预览，HDR 文件输出需要输入画面保有高光信息。窗口识别、自动滚动及多屏限制见[操作指南](docs/DAILY.md#linux-桌面)

## 常用操作

| 操作 | macOS | Windows / Linux 建议键位 |
| --- | --- | --- |
| 开始截图或完成滚动拼接 | Option + A | Alt + A |
| 选择录制区域或停止录制 | Option + W | Alt + W |
| 贴出剪贴板图片 | Option + S | Ctrl + Shift + P |
| 显示或隐藏屏幕标注工具栏 | Control + Option + D | Ctrl + Alt + D |

截图后按 **Enter** 复制、**S** 保存、**T** 原位贴图、**O** 识别文字或 **L** 滚动截图。在 Mac 和 Windows 上滚动时可直接按 **Esc** 取消，Linux 可用滚动工具栏取消。录屏框选时按 **F** 扩至全屏，按 **Enter** 开始录制。

## 参与项目

欢迎按[贡献指南](CONTRIBUTING.md)提交改进。复现显示问题时，请说明系统、缩放比例和 HDR 状态，并优先使用合成测试图。涉及安全问题请参阅[私密反馈说明](SECURITY.md)。

## 许可与来源

瞬影采用 [Apache License 2.0](LICENSE)。早期版本曾在 SeePUI 的工作区开发，当前项目的重写范围和复用记录见[代码来源](docs/ORIGINS.md)。第三方材料遵循各自的许可，详见 [NOTICE](NOTICE.txt) 和[第三方声明](THIRD_PARTY.md)。

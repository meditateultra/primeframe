# PrimeFrame

外出拍摄、打鸟时，你是不是也经常开启连拍，回来却要面对一大堆差不多的照片？**连拍一时爽，删图火葬场。**

PrimeFrame 帮你减轻筛图的负担：给照片的审美表现打分，筛掉重复或相似的照片，让你更快挑出想保留的照片并导出。

## 1. 功能

- 自动给照片打分（0–100 分），按分数或保留比例挑选照片。
- 找出重复或相似照片，每组保留评分最高的一张，支持调整相似度并复查结果。
- 查看照片大图，手动标记保留或淘汰。
- 同一文件夹里的同名 JPG 和 RAW（相机原始照片文件）一起导出，保留原有文件夹结构。
- 评分和检测相似照片时显示进度条，可查看已处理张数和百分比。

照片都在本机处理，不会上传。“淘汰”只做标记，导出只复制文件，不会删除或修改原照片。

## 2. 安装

从 [PrimeFrame 安装包](https://github.com/meditateultra/primeframe/releases/latest) 下载对应系统版本。

- **Mac**：macOS 11 或更新版本，M 系列芯片。双击 `.pkg` 文件安装，再从“应用程序”打开。
- **Windows**：Windows 10（1903 或更新版本）或 Windows 11，64 位。双击 `*-Setup.exe` 安装，再从开始菜单打开。安装需要管理员权限。

目前不支持 Intel Mac 和 Linux。安装包已包含运行所需文件，无需另装其他软件。首次安装或打开时，系统可能显示安全提示。

## 3. 使用

1. 点击“选择目录”，选择照片所在的文件夹或 SD 卡。
2. 等待自动评分完成，按“最低评分”或“前百分比”筛选，也可手动保留、淘汰照片。
3. 需要去重时，打开“相似图片”，调整“相似度阈值”后点击“检测相似照片”。
4. 点击“导出保留项”，选择保存目录；在“相似图片”中可点击“导出检测结果”。

相似度阈值范围为 1–10。数值越大，越容易把照片判为相似，也更容易误判。

## 4. 源码运行

系统要求同上。先安装 [Git](https://git-scm.com/) 和 [Rust](https://rustup.rs/)（最新稳定版）。

- **Mac**：安装命令行开发工具，在终端执行 `xcode-select --install`。
- **Windows**：安装 [Visual Studio 2022 Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)，勾选“使用 C++ 的桌面开发”和 Windows 10 或 11 SDK。Rust 选择 64 位 MSVC 版本，使用“x64 Native Tools Command Prompt for VS 2022”运行下面的命令。

下载源码并进入项目目录：

```shell
git clone https://github.com/meditateultra/primeframe.git
cd primeframe
```

在项目目录编译并启动。第一条命令编译，第二条打开软件：

```shell
cargo build --release --locked
cargo run --release --locked
```

项目已包含评分所需的模型文件，无需另行下载。首次编译会联网下载其他所需文件，耗时较长。

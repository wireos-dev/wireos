# WireOS

[![CI](https://github.com/wireos-dev/wireos/actions/workflows/ci.yml/badge.svg)](https://github.com/wireos-dev/wireos/actions/workflows/ci.yml)

[English](../../../README.md) · [繁體中文](../zh-TW/README.md)

> 本文译自英文版 README。内容以英文版为准，译文可能落后于英文版。

**整个操作系统和它集成的 AI agent 都是开源的，完全由你掌控。** agent 的 prompt、能调用的工具、运行时所在的 sandbox，
以及编写 app 的 harness，全都在这些 repository 里，采用 MIT 许可证。你可以在自己的 server 上运行
它们，并自己选择模型：现在可以用 OpenRouter 上的任何模型，之后也可以用 self-hosted 的
open-weight LLM。

**试用演示：<https://demo.wireos.dev>**。AI agent 在里面有两种用法。WireOS 原生 app
Calendar、Reminders 和 Notes 下方各有一个提示栏：说出要做什么，例如“周五中午和 Amy
吃午饭”，agent 就会用这个 app 的工具去做。在主屏幕上用一行字描述你想要的 app，agent 就会
写出它、构建它，并在沙箱里运行。

[![WireOS 的 agent 导览：在首页用一句话写出一个 app，在 Calendar 把明天的会议推迟一小时，在 Reminders 先问清楚要做什么再加上旅行前的提醒，以及在 Notes 写一则笔记](https://raw.githubusercontent.com/wireos-dev/media/main/ai-tour-small-v0_9_0.webp)](https://demo.wireos.dev)

> [!WARNING]
> **WireOS 还处于早期阶段，会有 bug。** 演示和代码都可能出问题，发现了请告诉我们。也欢迎自己动手修复，如何构建和测试改动请见 [构建与运行](../../building-and-running.md)。
>
> [报告 Bug](https://github.com/wireos-dev/wireos/discussions/new?category=bugs) · [建议功能](https://github.com/wireos-dev/wireos/discussions/new?category=ideas) · [提供反馈](https://github.com/wireos-dev/wireos/discussions/new?category=general)

WireOS 是一个研究项目，目标是快速进行“AI 与操作系统集成”的 UX 实验。所有 app
都运行在云端服务器上，手机、平板或电脑上的浏览器则是它的远程显示端（display）。

它的灵感来自：

1. **X11**，一个面向网络的窗口系统。App 运行在服务器上；你设备上的显示端把它们
   画出来，并把你的输入传回去。X11 早在 1987 年就把这件事做对了。WireOS 还是那个
   想法，只是用此后 40 年里积累的经验重新做了一遍；下表比较两者。
2. **4.3BSD 的 `make build`（1986）**，FreeBSD 称之为 `make world`，**以及
   FreeBSD 的 ports（1994）**：系统核心和 app 都从源代码构建，方法尽可能简单。
   WireOS 要靠 ports 来运行 Linux 命令行程序、Node.js app 和 Android
   app。小型的研究型操作系统在初期通常只能拿玩具程序做实验；有了我们设计的 ports，WireOS
   从一开始就能拿功能完整的 app 做实验。
   目前已支持 Linux 命令行程序（在 Terminal 里运行），其他种类 app 的移植仍在进行中。
3. **合成器（compositor）**：NeXTSTEP（1989）、Mac OS X 的 Quartz Compositor
   （2001）、iPhone 上的 Core Animation（2007），以及 Wayland（2008）。
4. **The Elm Architecture（2015）**：WireOS 的原生 app 遵循 Model-View-Update 模式。
5. **在沙箱中运行的 app**：我们使用 [Bubblewrap](https://github.com/containers/bubblewrap)，
   它的历史渊源很多，可以追溯到 Version 7 Unix 的 `chroot`（1979）。
6. **Defaults 数据库**：SunOS 3.0（1986）里 SunView 的 defaults 数据库，以及 NeXTSTEP
   的 defaults（1989），把每个程序的设置以 (application, key) → value 存在同一个地方。
   WireOS 也这样保存每个 app 的设置，并转换成每个 port 自己的配置文件：Terminal 的字号和
   theme 跟其他 app 一样，都在 Settings app 里设置（[统一设置](../../unified-settings.md)）。
7. **Generative UI 的研究**：在运行时根据用户的输入生成的用户界面。见一篇
   [survey paper](https://arxiv.org/abs/2612.10732)。
8. **Computer-use agent 与 [OpenClaw](https://github.com/openclaw/openclaw)（2025）**：
   见 [MCPWorld](https://arxiv.org/abs/2506.07672)，一个针对 API、GUI 与混合式
   computer-use agent 的 benchmark。

| | X11（1987） | WireOS |
|---|---|---|
| 线路上传输的内容 | 绘图命令 | 由图层（layer）组成的场景图（scene graph），通过 [ViewWire](https://github.com/wireos-dev/viewwire) 传输。一次改动只占几个字节 |
| 渲染 | 由 X server 渲染，基本靠软件 | 用 WebGPU 在 GPU 上合成：3D 变换、模糊、玻璃效果、HDR |
| 动画 | App 自己画每一帧 | App 只需声明一次动画。显示端按自己的时钟播放，所以网络慢时依然流畅 |
| 语言 | C | 核心用 Rust。Widget（界面组件）和 app 用 TypeScript，也可以移植其他语言写的 app：Terminal 就是用 C 移植的 Ghostty |
| 编写 app | 用回调去修改 widget | 和 Elm、React 一样：`update` 修改状态，`view` 描述该状态下的 widget。每次新的描述都会与屏幕上的 widget 进行协调（reconcile），所以只发送有变化的图层 |
| 隔离 | 任何 app 都能读取其他 app 的窗口和输入 | 每个 app 都是一个独立的进程，运行在沙箱里，它发出的每一条消息都要经过系统校验 |
| 显示端 | 安装在设备上的 X server | 一个网页：一个 WebAssembly 模块加上它的 JavaScript glue，压缩后约 170 KB，所有 app 共用同一个 |

它不是远程桌面。VNC 和 RDP 抓取现有桌面的屏幕画面，再以压缩后的图像或视频发送出去，
所以连接不好时文字会变糊，每个动画也都要消耗带宽。延迟还有物理上的下限：光在光纤中
每毫秒约走 200 公里，美国东岸到西岸的 RTT 是 55 到 80 ms。远程桌面的动画每一帧、
对每一次拖拽的响应，都要跑这段距离，于是到得晚又不均匀。WireOS 发送的是图层，而不是像素：
你的设备按原生分辨率渲染这些图层，什么都不会糊。动画只发送一次，由显示端按自己的时钟
播放；拖拽和滚动直接在设备上移动图层，不必等服务器。

WireOS 还处在早期阶段。它打算做成什么样，请看[文档](../../overview.md)。

## 为什么要做这件事？

大型语言模型（LLM）的能力越来越强，很多人都在问，应该怎样把 AI 做进操作系统里。目前
还没有人知道答案。要找到答案就得做实验，而如今的桌面和移动系统很难拿来做实验：数千万到
数亿行代码、几十年沉淀下来的设计规范，还有必须保持的兼容性。AOSP（Android Open Source
Project）可以拿来实验 AI 操作系统，但要对它做深层的改动是一项让人望而却步的工作：
Android 17 有超过 1 亿 8 千万行代码，分布在 1,000 多个 Git 仓库里。

WireOS 是一个研究项目，为快速尝试各种想法而做。它的代码量很小，不到 10 万行。
而且因为每个 app 都运行在服务器上，实验不受设备资源的限制。

**AI 集成。** Calendar、Reminders 和 Notes 同时也是 Model Context Protocol（MCP）
server。它们下方各有一个提示栏（prompt field）：说出要做什么，例如“周五中午和 Amy
吃午饭”，模型就会通过 OpenRouter，用这个 app 的工具去做，而 app 在每次更改前都会先
问你（[LLM 集成](../../llm-integration.md)）。在手机上，每个 app 要么得在云端有自己的
MCP server，要么得先安装到设备上，助手才能调用它。在 WireOS 里，app 本来就并排运行在
服务器上，模型可以直接接触到它们。而且，用数据来描述的 UI，也正是模型能够写出来的
UI：在主屏幕的输入栏“Create an app for me…”里，模型会用 TypeScript 写出一个 app，
在沙箱里离线构建、试用，再放到主屏幕上；它作为不受信任的代码运行，而且没有 JIT
（[AI 生成的 app](../../generative-apps.md)）。每个 AI 生成的 app 都运行在自己的沙箱里，
完全没有网络，连 socket 都开不了：它只能通过系统上网，由系统以 HTTPS 去抓取 app 声明过、
用户也允许的 host。云端 OS 之所以能把模型写的代码关得这么紧，是因为服务器是 Linux，有
namespace、seccomp 和 cgroup。要直接在 iOS 或 Android 上做到同样的安全性，可能得改操作系统
的底层：iOS 不让 app 启动另一个 process，也不让它运行下载来的原生代码；Android 则没办法让
app 自己做出一个能限制内存与 CPU 时间的沙箱
（[在设备上运行服务器](../../server-on-device.md)）。

**安全。** 为什么不直接用 web？web 已经是跨平台 app 的首选。原因是把 AI 助手写成一个
巨大的 monolithic（单体式）JavaScript 程序，各部分之间就没有任何隔离。

尽管如此，web 的架构仍有很多值得学习的地方。Chrome 把不受信任的页面放在沙箱化的 renderer 进程里，并校验它们发出的
每一条 IPC 消息；一个内置 AI 的系统至少也得做到这一点，而且随后还要面对一个更难的
问题：穿过这些边界的是给模型读的文本，而提示注入（prompt injection）可以穿过任何
进程边界。把 app 搬到云端并不能解决这个问题，但能让它变得更容易着手处理：

- 系统和每个 app 都在同一个地方一次更新完毕，而不是在几十亿台设备上分别更新，
  其中许多设备再也不会得到更新。
- App 和模型做了什么，可以直接在 AI 运行的服务器上监控，提示注入也包括在内，不必
  依赖设备端的日志。
- 可以尝试细粒度的权限，而且不必顾及向后兼容：例如我可以允许助手读我 Zotero 文献库里的论文，
  但不能读我的笔记本。
- 没有跨站脚本（XSS）的问题。WireOS 的 app，包括 AI 生成的 app，都是在服务器上运行的原生程序：
  它们发送的是作为数据的场景图（scene graph），从来不是 HTML 或 JavaScript，所以它们的代码
  不会在浏览器里运行。display 是编译成 WebAssembly 的 Rust，采用严格的 Content Security Policy
  与 Trusted Types，只用图层里验证过的值构建网页。就连唯一用到浏览器 HTML 编辑功能的 rich text
  编辑器，也只从解析过的 Markdown 生成元素，粘贴的内容一律作为纯文本。

**到处都是同一个会话。** 我平时在一台云端机器上用 tmux 工作，换到手机、平板或笔记本
电脑上都能 attach 回同一个 session。WireOS 想让不整天泡在终端里的人也能这样。这也是
MIT 的 Project Athena（X11 的诞生地）当年想为一座校园做到的事：无论坐在哪个座位上，用到的
都是同一套计算环境。

更完整的论述见[设计理念](../../philosophy.md#why-do-this)。

## App 之间如何隔离

显示端连接的是服务器，从来不是 app。每个用户有一个 launcher service（启动器服务），
它是该用户名下唯一受信任的进程。主屏幕本身是一个 app，即 launcher app，或者
orchestrator（一个实验，目前还不能打开任何 app）；用户打开的每个 app 也各是一个独立的进程。launcher service 把它们全都启动在沙箱里，并在显示端
看到之前，先校验它们发出的每一条消息。App 通过第二条连接，也就是 system
channel（系统通道），向系统发出请求，而且只能发出其权限允许的请求：launcher app
可以请求打开某个 app；Calendar、Reminders 和 Notes 提供自己的工具，供 agent 为提示
调用；AI 生成的 app 可以从用户允许的主机抓取数据；没有权限的 app 则根本没有这条
连接。持有模型密钥的 agent，以及为 AI 生成的 app 抓取数据的 fetcher，都是系统自己的
进程，各自在一个有网络的沙箱里。原生 app 在服务器自己的 `/usr`
上运行，而且是只读的；port（例如 Terminal）则在它自己的 container image 上运行，也就是
它的 recipe 构建出来的 root file system，完全看不到服务器的文件。

```mermaid
flowchart LR
    display("显示端<br/>在用户的设备上")

    subgraph machine["服务器（一台机器）"]
        direction LR
        server("wireos-server")
        service("Launcher service<br/>每个用户一个")

        subgraph sandbox0["沙箱"]
            home("Launcher app<br/>主屏幕")
        end
        subgraph sandbox1["沙箱"]
            app1("原生 app")
        end
        subgraph sandbox2["沙箱，使用 port 自己的 container image"]
            app2("移植的 app<br/>例如 Terminal")
        end
        subgraph sandbox3["沙箱，有网络"]
            agent("Agent<br/>持有模型的密钥")
            fetcher("Fetcher<br/>为 AI 生成的 app 抓取")
        end

    end

    planned("有待加入：<br/>每个用户的限制、<br/>每个原生 app 各自的镜像、<br/>网络规则、<br/>系统调用过滤器、<br/>登录")

    display <-- "WebSocket" --> server
    server <-- "socket" --> service
    service <-- "ViewWire 流，<br/>每条消息都经过检查" --> home
    service <-. "system channel，<br/>受权限限制" .-> home
    service <-- "ViewWire 流，<br/>每条消息都经过检查" --> app1
    service <-- "ViewWire 流，<br/>每条消息都经过检查" --> app2
    sandbox0 -.- planned
    sandbox1 -.- planned
    sandbox2 -.- planned
    service <-- "MCP，打开的 app 的工具" --> agent
    service <-- "允许的抓取" --> fetcher
    agent <-- "HTTPS" --> internet("OpenRouter，以及<br/>公开的主机")
    fetcher <-- "HTTPS" --> internet

    linkStyle 3 stroke:#db2777,stroke-width:3px,stroke-dasharray:3 5
    style machine fill:#f8fafc,stroke:#94a3b8,stroke-width:2px,color:#111827
    style display fill:#fee2e2,stroke:#dc2626,stroke-width:3px,color:#111827
    style server fill:#dbeafe,stroke:#2563eb,stroke-width:3px,color:#111827
    style service fill:#d1fae5,stroke:#059669,stroke-width:3px,color:#111827
    style sandbox0 fill:#fef3c7,stroke:#d97706,stroke-width:3px,color:#111827
    style sandbox1 fill:#fef3c7,stroke:#d97706,stroke-width:3px,color:#111827
    style sandbox2 fill:#fef3c7,stroke:#d97706,stroke-width:3px,color:#111827
    style home fill:#fce7f3,stroke:#db2777,stroke-width:3px,color:#111827
    style app1 fill:#cffafe,stroke:#0891b2,stroke-width:3px,color:#111827
    style app2 fill:#cffafe,stroke:#0891b2,stroke-width:3px,color:#111827
    style sandbox3 fill:#fef3c7,stroke:#d97706,stroke-width:3px,color:#111827
    style agent fill:#e0e7ff,stroke:#4f46e5,stroke-width:3px,color:#111827
    style fetcher fill:#e0e7ff,stroke:#4f46e5,stroke-width:3px,color:#111827
    style internet fill:#f1f5f9,stroke:#64748b,stroke-width:2px,color:#111827
    style planned fill:#f3e8ff,stroke:#9333ea,stroke-width:3px,stroke-dasharray:6 4,color:#111827
```

在沙箱里，app 只能看到自己的可执行文件和系统库，都以只读方式挂载，除此之外什么也
看不到：没有其他 app 或其他用户的文件，没有其他进程，也没有网络。AI 生成的 app 同样没有网络，而是通过系统，从它声明过、
用户也允许的主机抓取数据。如果 app 是
Linux 软件的 port（目前只有 Terminal），它看到的不是系统库，而是构建它的
container image，并且可以写入自己的主目录，每次启动时主目录都是空的。每个 app 都有
内存、任务数和 CPU 时间的限制。之后还会做更多
加固（hardening），也有一些东西目前尚未受到保护；[安全性](../../security.md)列出了哪些已经到位、
哪些还没有，以及[下一步要做什么](../../security.md#the-sandbox-step-by-step)。

### AI 生成的 app

模型写出的 app 是没有人读过的不受信任代码。下图由外而内画出包住它的每一层，从外侧的
systemd unit 到内侧它自己的沙箱，以及它能离开这些层的每一条路径。

```mermaid
%%{init: {"flowchart": {"wrappingWidth": 420}}}%%
flowchart TB
    model("Model, through OpenRouter")

    subgraph unit["systemd unit: no capability, NoNewPrivileges, read-only system, a filter for system calls"]
        direction TB
        subgraph making["Making the app"]
            direction LR
            agent("Agent<br/>holds the model's key")
            tools("Generator's tools<br/>write_file, edit_file, build_and_try, finish<br/>source only: 12 files in src/ at most")
            build("Build sandbox<br/>tsc, then bun build<br/>no network, the kit read-only,<br/>writes only the bundle")
        end

        service("Launcher service<br/>checks every message;<br/>answers only the permission net")

        subgraph cgroup["cgroup: limits of memory, tasks, and CPU time"]
            subgraph sandbox["bubblewrap sandbox"]
                direction LR
                app("AI-generated app<br/>Bun with its JIT off:<br/>no writable and executable memory")
                walls("Namespaces of its own: only loopback,<br/>no other process, host name wireos<br/>Bun, its libraries, and the bundle, read-only:<br/>no /usr, no shell, no setuid file<br/>no_new_privs, no capability")
                seccomp("A seccomp filter of its own:<br/>fewer system calls, and no memory<br/>made writable and executable<br/>(coming soon)")
            end
        end

        fetcher("Fetcher<br/>GET over HTTPS, public addresses only,<br/>each redirect checked,<br/>pictures re-encoded as PNG")
    end

    display("Display in the browser<br/>draws a scene graph, data:<br/>none of the app's code runs there")
    internet("Public hosts")
    stopped("Stopped: sockets, DNS, and UDP;<br/>other hosts and the machine's sockets;<br/>shells, sudo, and FFI")

    model <-- "tool calls" --> agent
    agent -- "source" --> tools
    tools --> build
    build -- "one bundle" --> app
    app <-- "ViewWire stream and<br/>system channel: one socket" --> service
    service -- "validated layers" --> display
    service -- "net.fetch: https, port 443,<br/>a host the app declared<br/>and the user allowed,<br/>4 at once, 60 a minute" --> fetcher
    fetcher <-- "HTTPS" --> internet
    fetcher -. "pictures, by a random token" .-> display
    app -. "anything else" .-x stopped

    linkStyle 9 stroke:#dc2626,stroke-width:3px
    style unit fill:#f8fafc,stroke:#94a3b8,stroke-width:2px,color:#111827
    style making fill:#f1f5f9,stroke:#64748b,stroke-width:2px,color:#111827
    style cgroup fill:#ffedd5,stroke:#ea580c,stroke-width:3px,color:#111827
    style sandbox fill:#fef3c7,stroke:#d97706,stroke-width:3px,color:#111827
    style model fill:#e0e7ff,stroke:#4f46e5,stroke-width:3px,color:#111827
    style agent fill:#e0e7ff,stroke:#4f46e5,stroke-width:3px,color:#111827
    style tools fill:#d1fae5,stroke:#059669,stroke-width:3px,color:#111827
    style build fill:#fef3c7,stroke:#d97706,stroke-width:3px,color:#111827
    style service fill:#d1fae5,stroke:#059669,stroke-width:3px,color:#111827
    style app fill:#cffafe,stroke:#0891b2,stroke-width:3px,color:#111827
    style walls fill:#fffbeb,stroke:#d97706,stroke-width:1px,color:#111827
    style seccomp fill:#ffffff,stroke:#6b7280,stroke-width:2px,stroke-dasharray:6 4,color:#6b7280
    style fetcher fill:#e0e7ff,stroke:#4f46e5,stroke-width:3px,color:#111827
    style display fill:#fee2e2,stroke:#dc2626,stroke-width:3px,color:#111827
    style internet fill:#f1f5f9,stroke:#64748b,stroke-width:2px,color:#111827
    style stopped fill:#fecaca,stroke:#dc2626,stroke-width:3px,stroke-dasharray:6 4,color:#111827
```

模型只能通过 generator 的工具写 TypeScript 源代码，构建则在没有网络的沙箱里
进行。之后 app 运行在自己的沙箱里，里面只有以只读方式挂载的 Bun、Bun 加载的库和 bundle，
机器上的其他东西一概没有（[设计决策 37](../../design-decisions.md#37-an-ai-generated-app-sees-its-runtimes-libraries-and-nothing-else-of-usr)）：没有 shell、
没有 setuid 程序；JIT 关闭，所以没有同时可写又可执行的内存
（[设计决策 35](../../design-decisions.md#35-a-model-writes-an-app-from-a-description-which-is-built-offline-and-runs-as-an-untrusted-app-without-a-jit)）。
它除了 loopback 之外没有任何网络接口，所以 `fetch`、socket 和 DNS 查询
都会失败。它唯一的通道是通往 launcher service 的 socket，service 会检查每一条消息：display
收到的是以数据表示的 scene graph，绝不是 HTML 或 JavaScript；唯一会被响应的 request 是
`net.fetch`，由 fetcher 代它向它声明过、用户也允许的主机抓取。

测试会从沙箱内部逐一尝试这些出路，每一条都必须失败；[安全性](../../security.md#an-ai-generated-app)
列出了这些测试，[AI 生成的 app](../../generative-apps.md#security) 说明了设计。每个 app 各自的
seccomp filter 尚未到位：目前只有位于所有 app 之下的 systemd unit 的 filter 在限制 system call。

> [!CAUTION]
> **Terminal 是 WireOS 目前安全上最脆弱的地方。** 它运行一个 shell，所以任何连得到 server
> 的人，都能运行 Terminal 镜像里的任何程序。在每个 app 都有自己的 seccomp filter
> 之前，所有 system call 它都能调用；而且目前没有任何针对用户的限制，用户甚至不必登录。
> 即便如此，我们暂时还是保留 Terminal，作为实验需要 shell 和 Linux 工具的 agent
> 的地方，例如 WireOS 将来要集成的 OpenClaw 或 Hermes Agent。请不要把它开放给你不信任的用户：
> `make-world.sh --without-ports` 会构建不含它的系统，[安全性](../../security.md#an-app-from-a-container-image)
> 列出了它的缺口。

## 构建与运行

整个系统由五个仓库组成。这个仓库包含服务器、launcher service、launcher app、
system UI、Settings app、agent 和 fetcher，它的脚本会把另外四个仓库，即 ViewWire、两个 app 的仓库和 Linux 软件的 ports，克隆到
`world/` 下，再把所有内容构建到 `out/` 中。

### Linux

在 Debian 或 Ubuntu 上，需要安装 `git`、C 编译器、`bubblewrap`（用来把 app 放进沙箱）、
`podman`（用来构建 Terminal 的 container image），以及 Rust 及其 WebAssembly target：

```sh
sudo apt install git curl build-essential bubblewrap podman
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

`rustup` 询问时，选择标准安装，也就是 1。只有加载过 `~/.cargo/env` 的 shell 才能找到
Rust 的命令；如果你的 shell 启动文件（例如 `~/.bashrc`）没有加载它，请加上：

```sh
if [ -d "$HOME/.cargo" ]; then
  . "$HOME/.cargo/env"
fi
```

然后在新的 shell 里添加 Rust 的 WebAssembly target：

```sh
rustup target add wasm32-unknown-unknown
```

ViewWire 的网页显示端还需要 `wasm-bindgen` CLI，而且版本必须与它要求的完全
一致。如果装的是别的版本，构建会失败，并打印出安装正确版本的命令。目前是：

```sh
cargo install --locked wasm-bindgen-cli --version 0.2.130
```

然后构建并运行：

```sh
git clone https://github.com/wireos-dev/wireos
cd wireos
./scripts/make-world.sh
./scripts/start-world.sh
```

再打开 <http://localhost:8080/>。提示栏需要一个 [OpenRouter](https://openrouter.ai/)
API key：启动服务器之前，按 [.config/README.md](../../../.config/README.md) 的说明放进
`.config/openrouter.toml`，或在 Settings › System 里填入你自己的。没有 key 时，这些
输入栏会显示为灰色，并说明缺少 key。`start-world.sh` 会在 `systemd-run` 给的
cgroup 里启动服务器，服务器在其中限制每个 app 的资源（[构建与运行](../../building-and-running.md#resource-limits)）。第一次构建会为各个 port 的 image 下载 Debian 的
base image 和软件包；port 是移植过来的现有 Linux 软件，例如移植自 Ghostty 的 Terminal。
没有 `podman` 时，`./scripts/make-world.sh --without-ports` 会构建 ports 以外的所有内容。

### 安装为服务

在有 `systemd` 的 Linux 上，可以把 `make-world.sh` 构建好的系统安装为服务，开机时就会启动，共三个步骤：

1. **安装**：把 `make-world.sh` 构建好的内容装进 `/opt/wireos` 并启动，
   监听 127.0.0.1:8080，供 reverse proxy 使用，以系统用户 `wireos` 运行，第一次安装时会自动创建这个用户。再运行一次就是升级：每次安装都是一个独立的版本，
   保留最近 3 个，所以可以用 `--rollback` 回到上一版：

   ```sh
   sudo ./scripts/install-world.sh
   sudo ./scripts/install-world.sh --rollback   # 回到上一版
   ./scripts/install-world.sh --versions        # 列出保留的版本
   sudo ./scripts/install-world.sh --rollback v0.8.0   # 回到其中一个版本
   ```

2. **给它模型的 key**：如果需要 app 下方的 prompt 字段和生成 app，
   就把 [OpenRouter](https://openrouter.ai/) 的 key 放进
   `/opt/wireos/etc/openrouter.toml`，再重启服务。这个文件由安装时创建，
   内容为空，属于 root，mode 600。服务只在启动时读取它；没有 key，
   系统就在没有模型的情况下运行。升级和 rollback 都会保留它，安装也从不复制
   checkout 里的 key：

   ```sh
   sudoedit /opt/wireos/etc/openrouter.toml    # api_key = "sk-or-v1-..."
   sudo systemctl restart wireos
   ```

3. **操作服务**：用 `systemctl` 控制，用 `journalctl` 查看日志：

   ```sh
   sudo systemctl stop wireos                 # 停止服务器和所有 app
   sudo systemctl start wireos
   sudo systemctl disable --now wireos        # 停止，开机时也不再启动
   sudo systemctl enable --now /opt/wireos/system/wireos.service
   journalctl -u wireos -f                    # 服务器和 app 的日志
   ```

服务受加固过的 `systemd` unit 限制。`./scripts/install-world.sh --print` 会列出它要执行的每一条命令，
但不会真的执行。`sudo ./scripts/uninstall-world.sh` 会移除服务和 `/opt/wireos`，只留下用户，要移除它请用 `sudo userdel wireos`。

[构建与运行 WireOS](../../building-and-running.md#installing) 里有详细说明。

服务的日志就是 journal：包括服务器、每个 launcher service 和每个 app，记录每个
app 何时启动和停止、怎样放进 sandbox、为什么停止，以及用了多少资源。

```sh
journalctl -u wireos -f                    # 实时显示
journalctl -u wireos -b                    # 本次开机以来
journalctl -u wireos --since "1 hour ago"  # 最近一小时
journalctl -u wireos | grep 'app Terminal' # 单个 app
```

### 从另一台机器打开

服务器监听在 `127.0.0.1:8080`，所以只有它所在的那台机器能连上。要从另一台机器打开，
最简单的方法是 SSH tunnel，把本机的端口转发到服务器的端口：

```sh
ssh -N -L 8080:localhost:8080 user@host
```

`ssh` 运行期间，在那台机器上打开 <http://localhost:8080/>。

如果要用自己的域名、通过 HTTPS 提供服务，可以在前面放
[Caddy](https://caddyserver.com/)，它会自己获取并续期证书。先把 DNS 名称（例如
`wireos.example.com`）指向这台机器，在防火墙放行端口 80 和 443，然后：

```sh
sudo apt install caddy
sudo tee /etc/caddy/Caddyfile <<'END'
{
    # The admin API on a Unix socket only the user caddy reaches, not on
    # 127.0.0.1:2019, which every process of the machine reaches.
    admin unix//var/lib/caddy/admin.sock
}

wireos.example.com {
    encode zstd gzip {
        # Caddy's default types, plus WebAssembly.
        match {
            header Content-Type text/*
            header Content-Type application/javascript*
            header Content-Type application/json*
            header Content-Type application/xml*
            header Content-Type image/svg+xml*
            header Content-Type application/wasm*
        }
    }
    reverse_proxy 127.0.0.1:8080
}
END
sudo systemctl restart caddy
```

之后 `https://wireos.example.com/` 就会打开 launcher。目前还没有登录功能：任何能打开
这个页面的人，都会在这台机器上运行 app，每个 app 各自在沙箱里。
[Serving it over HTTPS](../../building-and-running.md#serving-it-over-https)
逐行说明这份配置。`encode` 会压缩传输的内容，包括 display 的
WebAssembly，大约只剩四分之一。第一段配置把 Caddy 的 admin API 从本机的 loopback
移到 Unix socket，因为任何连得到它的人都能换掉整份配置；第一次要用 `restart`，因为
`reload` 已经会去连那个 socket，之后就能用 `reload`。如果 Caddy 已经在服务其他网站，
加上这段后用
`sudo -u caddy caddy reload --config /etc/caddy/Caddyfile --address 127.0.0.1:2019`
加载一次。

### macOS（Outdated）

这些步骤已经有一段时间没有试过。内容按照目前脚本的行为写成，但可能仍有遗漏。

安装 Xcode 命令行工具来代替那些 `apt` 软件包，其中包含 `git` 和 C 编译器；
`bubblewrap` 和 `podman` 不需要，在 macOS 上也无法运行。接着和 Linux 上一样，安装
Rust、它的 WebAssembly target 和 `wasm-bindgen` CLI：

```sh
xcode-select --install
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.130
```

Rust 要用 `rustup` 安装，不要用 `brew install rust`：Homebrew 的 Rust 不带
`rustup`，因而无法添加 WebAssembly target，网页显示端也就构建不出来。
`make-world.sh` 会自己下载 macOS 版的 Bun。

构建时不含 ports，启动 server 时不施加资源限制，因为 macOS 没有 cgroup，也没有
`systemd` 可以提供：

```sh
git clone https://github.com/wireos-dev/wireos
cd wireos
./scripts/make-world.sh --without-ports
WIREOS_LIMITS=none ./scripts/start-world.sh
```

macOS 上也没有 `bubblewrap`，所以 launcher service 在那里启动 app 时既没有沙箱，也
没有资源限制。用于开发没有问题，但不适合用于生产环境。ports（例如 Terminal）是放在
container image 里的 Linux 软件，需要沙箱才能启动，所以在那里不会构建，也打不开。

### 命令

| 命令 | 作用 |
|---|---|
| `./scripts/make-world.sh` | 把 `world.lock` 锁定的系统构建到 `out/`。如果 `world/` 下有检出（checkout）与 lock 不一致，就会停下来 |
| `./scripts/make-world.sh --local` | 按 `world/` 下各个检出当前的样子构建，包含你的改动 |
| `./scripts/make-world.sh --force` | 先询问，再把各个检出重置为 lock 锁定的版本，然后构建 |
| `./scripts/make-world.sh --without-ports` | 不构建 ports，用于没有 `podman` 的机器。这样 ports（例如 Terminal）就打不开 |
| `./scripts/make-ports.sh linux-ports/ghostty` | 只构建一个 port，这里是 Terminal，不构建其他内容。`--list` 会显示每个 port，以及它的 image 是否 up to date |
| `./scripts/start-world.sh` | 在 `127.0.0.1:8080` 启动 `out/` 里构建好的服务器，放在它自己的 cgroup 里，直到被停止。`--listen ADDRESS` 指定地址，`--demo` 按公开 demo 的方式运行；没有 `systemd` 的地方，用 `WIREOS_LIMITS=none` 在没有资源限制的情况下启动 |
| `./scripts/status-world.sh` | 显示每个仓库的状态：分支、提交、是否与 lock 一致，以及有改动的文件。加上 `--fetch` 会先从 GitHub 拉取（fetch） |
| `./scripts/check-world.sh` | 运行每个仓库的全部检查。需要先 `cargo install --locked cargo-deny` |
| `./scripts/bump-world.sh` | 把 `world.lock` 更新到 GitHub 上最新的提交，运行检查，然后提交 |
| `./scripts/release-world.sh 0.3.0` | 运行检查之后，把每个仓库都设为该版本号并打上 `v0.3.0` 这个 tag，然后推送 |
| `./scripts/make-clean.sh` | 删除 `out/`，即所有构建产物；如果有服务器正从那里运行，或那里某个 port 的源代码有未保存的工作，则不删除 |
| `./scripts/make-distclean.sh` | 连 `world/` 也一并删除；如果那里有工作成果会因此丢失，则不删除 |
| `sudo ./scripts/install-world.sh` | 把 `out/` 里的系统安装到 `/opt/wireos`，作为服务 `wireos`，或升级它。`--listen ADDRESS` 指定地址，`--demo` 按公开 demo 的方式运行 |
| `sudo ./scripts/uninstall-world.sh` | 删除服务和 `/opt/wireos`，保留用户 `wireos` |

要修改 ViewWire 或某个 app，请在 `world/` 下它的检出里进行，用
`make-world.sh --local` 测试改动，再从那里推送。
[构建与运行 WireOS](../../building-and-running.md) 里有详细说明，也讲了如何通过
HTTPS 对外提供这套系统。

## 许可证

[MIT](../../../LICENSE)

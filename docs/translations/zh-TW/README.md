# WireOS

[![CI](https://github.com/wireos-dev/wireos/actions/workflows/ci.yml/badge.svg)](https://github.com/wireos-dev/wireos/actions/workflows/ci.yml)

[English](../../../README.md) · [简体中文](../zh-CN/README.md)

> 本文譯自英文版 README。內容以英文版為準，譯文可能落後於英文版。

**整個作業系統和它整合的 AI agent 都是開源的，完全由你掌控。** agent 的 prompt、能呼叫的工具、執行時所在的 sandbox，
以及寫 app 的 harness，全都在這些 repository 裡，採用 MIT 授權。你可以在自己的 server 上執行
它們，並自己選擇模型：現在可以用 OpenRouter 上的任何模型，之後也可以用 self-hosted 的
open-weight LLM。

**試試 demo：<https://demo.wireos.dev>**。AI agent 在裡面有兩種用法。WireOS 原生 app
Calendar、Reminders 和 Notes 底下各有一個提示欄：說出要做什麼，例如「星期五中午和 Amy
吃午餐」，agent 就會用這個 app 的工具去做。在主畫面上用一行字描述你想要的 app，agent 就會
寫出它、建置它，並在沙箱裡執行。

[![WireOS 的 agent 導覽：在首頁用一句話寫出一個 app，在 Calendar 把明天的會議延後一小時，在 Reminders 先問清楚要做什麼再加上旅行前的提醒，以及在 Notes 寫一則筆記](https://raw.githubusercontent.com/wireos-dev/media/main/ai-tour-small-v0_9_0.webp)](https://demo.wireos.dev)

> [!WARNING]
> **WireOS 還在早期階段，會有 bug。** demo 和程式碼都可能出問題，發現了請告訴我們。也歡迎自己動手修正，怎麼 build 和測試改動請見 [建置與執行](../../building-and-running.md)。
>
> [回報 Bug](https://github.com/wireos-dev/wireos/discussions/new?category=bugs) · [建議功能](https://github.com/wireos-dev/wireos/discussions/new?category=ideas) · [提供意見](https://github.com/wireos-dev/wireos/discussions/new?category=general)

WireOS 是一個研究專案，目標是快速進行「AI 與作業系統整合」的 UX 實驗。所有 app
都在雲端伺服器上執行，手機、平板或電腦上的瀏覽器則是它的遠端顯示端（display）。

它的靈感來自：

1. **X11**，一套為網路而生的視窗系統。App 在伺服器上執行；你裝置上的顯示端負責
   把它們畫出來，再把你的輸入送回去。X11 在 1987 年就把這件事做對了。WireOS 是
   同一個想法，用其後 40 年學到的東西重新打造；下表比較兩者。
2. **4.3BSD 的 `make build`（1986）**，FreeBSD 稱之為 `make world`，**以及
   FreeBSD 的 ports（1994）**：系統核心和 app 都從原始碼建置，方法盡可能簡單。
   WireOS 要靠 ports 來執行 Linux 命令列程式、Node.js app 和 Android
   app。小型的研究型作業系統在初期通常只能拿玩具程式做實驗；有了我們設計的 ports，WireOS
   從一開始就能拿功能完整的 app 做實驗。
   目前已支援 Linux 命令列程式（在 Terminal 裡執行），其他種類 app 的移植仍在進行中。
3. **合成器（compositor）**：NeXTSTEP（1989）、Mac OS X 的 Quartz Compositor
   （2001）、iPhone 上的 Core Animation（2007），以及 Wayland（2008）。
4. **The Elm Architecture（2015）**：WireOS 的原生 app 遵循 Model-View-Update 模式。
5. **在沙箱中執行的 app**：我們使用 [Bubblewrap](https://github.com/containers/bubblewrap)，
   它的歷史淵源很多，可以追溯到 Version 7 Unix 的 `chroot`（1979）。
6. **Defaults 資料庫**：SunOS 3.0（1986）裡 SunView 的 defaults 資料庫，以及 NeXTSTEP
   的 defaults（1989），把每個程式的設定以 (application, key) → value 存在同一個地方。
   WireOS 也這樣保存每個 app 的設定，並轉換成每個 port 自己的設定檔：Terminal 的字級和
   theme 跟其他 app 一樣，都在 Settings app 裡設定（[統一設定](../../unified-settings.md)）。
7. **Generative UI 的研究**：在執行時依使用者的輸入產生的使用者介面。見一篇
   [survey paper](https://arxiv.org/abs/2612.10732)。
8. **Computer-use agent 與 [OpenClaw](https://github.com/openclaw/openclaw)（2025）**：
   見 [MCPWorld](https://arxiv.org/abs/2506.07672)，一個針對 API、GUI 與混合式
   computer-use agent 的 benchmark。

| | X11（1987） | WireOS |
|---|---|---|
| 線路上傳的內容 | 繪圖指令 | 由圖層（layer）組成的場景圖（scene graph），以 [ViewWire](https://github.com/wireos-dev/viewwire) 傳送。一次變更只花幾個位元組 |
| 算繪 | 由 X server 算繪，大多靠軟體 | 用 WebGPU 在 GPU 上合成：3D 變換、模糊、玻璃效果、HDR |
| 動畫 | App 自己畫每一個影格 | App 只宣告一次動畫。顯示端依自己的時鐘播放，所以網路慢的時候依然流暢 |
| 語言 | C | 核心用 Rust。Widget（介面元件）和 app 用 TypeScript，也可以移植其他語言寫的 app：Terminal 就是用 C 移植的 Ghostty |
| 寫一個 app | 用 callback 去改 widget | 和 Elm、React 一樣：`update` 改變狀態，`view` 描述該狀態下的 widget。每次新的描述都會和螢幕上的 widget 調和（reconcile），所以只送出有變動的圖層 |
| 隔離 | 任何 app 都能讀取其他 app 的視窗和輸入 | 每個 app 各自是一個行程（process），在沙箱裡執行，它送出的每一則訊息都由系統驗證 |
| 顯示端 | 安裝在裝置上的 X server | 一個網頁：一個 WebAssembly 模組加上它的 JavaScript glue，壓縮後約 170 KB，所有 app 共用同一個 |

它不是遠端桌面。VNC 和 RDP 擷取既有桌面的螢幕畫面，再以壓縮過的影像或影片送出，
所以連線品質差時文字會糊掉，每個動畫也都要耗頻寬。延遲還有物理上的下限：光在光纖中
每毫秒約走 200 公里，美國東岸到西岸的 RTT 是 55 到 80 ms。遠端桌面的動畫每一個影格、
對每一次拖曳的反應，都要跑這段距離，於是到得晚又不均勻。WireOS 送的是圖層，不是像素：
你的裝置以原生解析度算繪這些圖層，什麼都不會糊。動畫只送一次，由顯示端依自己的時鐘
播放；拖曳和捲動直接在裝置上移動圖層，不必等伺服器。

WireOS 還在早期階段。它打算成為什麼樣子，請看[文件](../../overview.md)。

## 為什麼要做這件事？

大型語言模型（LLM）的能力不斷提升，很多人都在問，該怎麼把 AI 做進作業系統裡。目前
還沒有人有答案。要找到答案得靠實驗，而今天的桌面和行動系統很難拿來做實驗：數千萬到
數億行程式碼、累積幾十年的設計規範，還有必須維持的相容性。AOSP（Android Open Source
Project）可以拿來實驗 AI 作業系統，但要對它做深層的修改是一件令人卻步的工作：
Android 17 有超過 1 億 8 千萬行程式碼，分散在 1,000 多個 Git repository 裡。

WireOS 是一個研究專案，為了能快速嘗試各種做法而做。它的程式碼很少，不到 10 萬行。
而且因為每個 app 都在伺服器上執行，實驗不受裝置資源的限制。

**AI 整合。** Calendar、Reminders 和 Notes 同時也是 Model Context Protocol（MCP）
server。它們底下各有一個提示欄（prompt field）：說出要做什麼，例如「星期五中午和 Amy
吃午餐」，模型就會透過 OpenRouter，用這個 app 的工具去做，而 app 在每次變更前都會先
問你（[LLM 整合](../../llm-integration.md)）。在手機上，每個 app 不是得在雲端有自己的
MCP server，就是得先安裝在裝置上，助理才能呼叫它。在 WireOS 裡，app 本來就並排跑在
伺服器上，模型可以直接接觸到它們。而且，以資料來描述的 UI，也正是模型能夠寫出來的
UI：在主畫面的欄位「Create an app for me…」裡，模型會用 TypeScript 寫出一個 app，
在沙箱裡離線建置、試用，再放到主畫面上；它以不受信任的程式碼執行，而且沒有 JIT
（[AI 生成的 app](../../generative-apps.md)）。每個 AI 生成的 app 都跑在自己的沙箱裡，
完全沒有網路，連 socket 都開不了：它只能透過系統上網，由系統以 HTTPS 去抓取 app 宣告過、
使用者也允許的 host。雲端 OS 之所以能把模型寫的程式碼關得這麼緊，是因為伺服器是 Linux，有
namespace、seccomp 和 cgroup。要直接在 iOS 或 Android 上做到同樣的安全性，可能得改作業系統
的底層：iOS 不讓 app 啟動另一個 process，也不讓它執行下載來的原生程式碼；Android 則沒辦法讓
app 自己做出一個能限制記憶體與 CPU 時間的沙箱
（[在裝置上執行伺服器](../../server-on-device.md)）。

**安全。** 為什麼不直接用 web？web 已經是跨平台 app 的首選。原因是把 AI 助理寫成一個
巨大的 monolithic（單體式）JavaScript 程式，各部分之間就沒有任何隔離。

儘管如此，web 的架構仍有很多值得學習的地方。Chrome 把不受信任的網頁放在沙箱化的 renderer 行程裡，並驗證它們送出的
每一則 IPC 訊息；內含 AI 的系統至少也需要做到這樣，而且接著還有一個更難的問題：
跨越這些邊界的是給模型讀的文字，而提示注入（prompt injection）可以穿過任何行程
邊界。把 app 搬到雲端並不能解決這個問題，但讓它變得比較容易著手：

- 系統和每個 app 都在同一個地方一次更新完畢，而不是在幾十億台裝置上各自更新，
  其中還有許多裝置永遠不會再更新。
- App 和模型做了什麼，可以直接在 AI 運作的伺服器上監控，提示注入也包括在內，不必
  依賴裝置端的記錄檔。
- 可以嘗試細粒度的權限，而且不必顧及回溯相容性：例如我可以允許助理讀我 Zotero 文獻庫裡的論文，
  但不能讀我的筆記本。
- 沒有跨站腳本（XSS）的問題。WireOS 的 app，包括 AI 生成的 app，都是在伺服器上執行的原生程式：
  它們送出的是當作資料的場景圖（scene graph），從來不是 HTML 或 JavaScript，所以它們的程式碼
  不會在瀏覽器裡執行。display 是編譯成 WebAssembly 的 Rust，套用嚴格的 Content Security Policy
  與 Trusted Types，只用圖層裡驗證過的值建構網頁。就連唯一用到瀏覽器 HTML 編輯功能的 rich text
  編輯器，也只從解析過的 Markdown 產生元素，貼上的內容一律當成純文字。

**到處都是同一個工作階段。** 我平常在一台雲端機器上用 tmux 工作，換到手機、平板或
筆電都能 attach 回同一個 session。WireOS 想讓不是整天待在終端機裡的人也能這樣。這也是
MIT 的 Project Athena（X11 的發源地）當年想為一座校園做到的事：不論坐在哪個位子，用到的
都是同一套運算環境。

更完整的論述在[設計理念](../../philosophy.md#why-do-this)裡。

## App 之間如何隔開

顯示端連上的是伺服器，從來不是 app。每位使用者有一個 launcher service（啟動器
服務），它是這位使用者名下唯一受信任的行程。主畫面本身是一個 app，也就是 launcher
app，或是 orchestrator（一項實驗，目前還不能開啟任何 app）；使用者開啟的每個 app
也各自是一個行程。launcher service 把它們全都啟動在沙箱
裡，並且在顯示端看到之前，先驗證它們送出的每一則訊息。App 透過第二條連線，也就是
system channel（系統通道），向系統送出請求，而且只能送出它的權限所允許的請求：
launcher app 可以請求開啟某個 app；Calendar、Reminders 和 Notes 提供自己的工具，
讓 agent 為提示呼叫；AI 生成的 app 可以從使用者允許的主機抓取資料；沒有權限的 app
則根本沒有這條連線。持有模型金鑰的 agent，以及為 AI 生成的 app 抓取資料的
fetcher，都是系統自己的行程，各自在一個有網路的沙箱裡。原生 app 在伺服器自己的
`/usr` 上執行，而且是唯讀的；port（例如 Terminal）則在它自己的 container image 上執行，
也就是它的 recipe 建出來的 root file system，完全看不到伺服器的檔案。

```mermaid
flowchart LR
    display("顯示端<br/>在使用者的裝置上")

    subgraph machine["伺服器（一台機器）"]
        direction LR
        server("wireos-server")
        service("Launcher service<br/>每位使用者一個")

        subgraph sandbox0["沙箱"]
            home("Launcher app<br/>主畫面")
        end
        subgraph sandbox1["沙箱"]
            app1("原生 app")
        end
        subgraph sandbox2["沙箱，使用 port 自己的 container image"]
            app2("移植的 app<br/>例如 Terminal")
        end
        subgraph sandbox3["沙箱，有網路"]
            agent("Agent<br/>持有模型的金鑰")
            fetcher("Fetcher<br/>為 AI 生成的 app 抓取")
        end

    end

    planned("尚待加入：<br/>每位使用者的上限、<br/>每個原生 app 各自的映像檔、<br/>網路規則、<br/>系統呼叫過濾器、<br/>登入")

    display <-- "WebSocket" --> server
    server <-- "socket" --> service
    service <-- "ViewWire 串流，<br/>每則訊息都經檢查" --> home
    service <-. "system channel，<br/>受權限限制" .-> home
    service <-- "ViewWire 串流，<br/>每則訊息都經檢查" --> app1
    service <-- "ViewWire 串流，<br/>每則訊息都經檢查" --> app2
    sandbox0 -.- planned
    sandbox1 -.- planned
    sandbox2 -.- planned
    service <-- "MCP，開啟中 app 的工具" --> agent
    service <-- "允許的抓取" --> fetcher
    agent <-- "HTTPS" --> internet("OpenRouter，以及<br/>公開的主機")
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

在沙箱裡，app 只看得到自己的執行檔和系統函式庫，都以唯讀方式掛載，除此之外什麼都
看不到：沒有其他 app 或其他使用者的檔案，沒有其他行程，也沒有網路。AI 生成的 app 同樣沒有網路，而是透過系統，從它宣告過、
使用者也允許的主機抓取資料。如果 app 是
Linux 軟體的 port（目前只有 Terminal），它看到的不是系統函式庫，而是建置它的
container image，並且可以寫入自己的家目錄，每次啟動時家目錄都是空的。每個 app 都有
記憶體、task 數量和 CPU 時間的上限。之後還會再做
更多強化（hardening），也有些東西目前尚未受到保護；[安全性](../../security.md)列出了
哪些已經就位、哪些還沒有，以及[接下來要做什麼](../../security.md#the-sandbox-step-by-step)。

### AI 生成的 app

模型寫出的 app 是沒有人讀過的不受信任程式碼。下圖由外而內畫出包住它的每一層，從外側的
systemd unit 到內側它自己的沙箱，以及它能離開這些層的每一條路徑。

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

模型只能透過 generator 的工具寫 TypeScript 原始碼，建置則在沒有網路的沙箱裡
進行。之後 app 跑在自己的沙箱裡，裡面只有以唯讀方式掛載的 Bun、Bun 載入的函式庫和 bundle，
機器上的其他東西一概沒有（[設計決策 37](../../design-decisions.md#37-an-ai-generated-app-sees-its-runtimes-libraries-and-nothing-else-of-usr)）：沒有 shell、
沒有 setuid 程式；JIT 關閉，所以沒有同時可寫又可執行的記憶體
（[設計決策 35](../../design-decisions.md#35-a-model-writes-an-app-from-a-description-which-is-built-offline-and-runs-as-an-untrusted-app-without-a-jit)）。
它除了 loopback 之外沒有任何網路介面，所以 `fetch`、socket 和 DNS 查詢
都會失敗。它唯一的通道是通往 launcher service 的 socket，service 會檢查每一則訊息：display
收到的是以資料表示的 scene graph，絕不是 HTML 或 JavaScript；唯一會被回應的 request 是
`net.fetch`，由 fetcher 代它向它宣告過、使用者也允許的主機抓取。

測試會從沙箱內部逐一嘗試這些出路，每一條都必須失敗；[安全性](../../security.md#an-ai-generated-app)
列出了這些測試，[AI 生成的 app](../../generative-apps.md#security) 說明了設計。每個 app 各自的
seccomp filter 尚未就位：目前只有位於所有 app 之下的 systemd unit 的 filter 在限制 system call。

> [!CAUTION]
> **Terminal 是 WireOS 目前安全上最脆弱的地方。** 它執行一個 shell，所以任何連得到 server
> 的人，都能執行 Terminal 映像裡的任何程式。在每個 app 都有自己的 seccomp filter
> 之前，所有 system call 它都能呼叫；而且目前沒有任何針對使用者的限制，使用者甚至不必登入。
> 即使如此，我們暫時還是保留 Terminal，作為實驗需要 shell 和 Linux 工具的 agent
> 的地方，例如 WireOS 未來要整合的 OpenClaw 或 Hermes Agent。請不要把它開放給你不信任的使用者：
> `make-world.sh --without-ports` 會建置不含它的系統，[安全性](../../security.md#an-app-from-a-container-image)
> 列出了它的缺口。

## 建置與執行

整個系統分成五個 repository。這一個放的是伺服器、launcher service、launcher
app、system UI、Settings app、agent 和 fetcher，它的 script 會把另外四個，也就是 ViewWire、兩個 app 的 repository 和 Linux
軟體的 ports，clone 到 `world/` 底下，再把所有東西建置到 `out/` 裡。

### Linux

在 Debian 或 Ubuntu 上，請安裝 `git`、C 編譯器、`bubblewrap`（用來把 app 放進沙箱）、
`podman`（用來建置 Terminal 的 container image），以及 Rust 和它的 WebAssembly
target：

```sh
sudo apt install git curl build-essential bubblewrap podman
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

`rustup` 詢問時，選擇標準安裝，也就是 1。只有載入過 `~/.cargo/env` 的 shell 才找得到
Rust 的指令；如果你的 shell 啟動檔（例如 `~/.bashrc`）沒有載入它，請加上：

```sh
if [ -d "$HOME/.cargo" ]; then
  . "$HOME/.cargo/env"
fi
```

接著在新的 shell 裡加上 Rust 的 WebAssembly target：

```sh
rustup target add wasm32-unknown-unknown
```

ViewWire 的網頁顯示端還需要 `wasm-bindgen` CLI，而且版本必須和它所要求的完全
一致。如果裝的是別的版本，建置會失敗，並印出安裝正確版本的指令。目前是：

```sh
cargo install --locked wasm-bindgen-cli --version 0.2.130
```

接著建置並執行：

```sh
git clone https://github.com/wireos-dev/wireos
cd wireos
./scripts/make-world.sh
./scripts/start-world.sh
```

然後開啟 <http://localhost:8080/>。提示欄需要一把 [OpenRouter](https://openrouter.ai/)
API key：啟動伺服器之前，照 [.config/README.md](../../../.config/README.md) 的說明放進
`.config/openrouter.toml`，或在 Settings › System 裡填入你自己的。沒有 key 時，這些
欄位會顯示為灰色，並說明缺少 key。`start-world.sh` 會在 `systemd-run` 給的
cgroup 裡啟動伺服器，伺服器在其中限制每個 app 的資源（[建置與執行](../../building-and-running.md#resource-limits)）。第一次建置會為各個 port 的 image 下載 Debian 的
base image 和套件；port 是移植過來的現有 Linux 軟體，例如移植自 Ghostty 的 Terminal。
沒有 `podman` 時，`./scripts/make-world.sh --without-ports` 會建置 ports 以外的所有東西。

### 安裝成服務

在有 `systemd` 的 Linux 上，可以把 `make-world.sh` 建置好的系統安裝成服務，開機時就會啟動，共三個步驟：

1. **安裝**：把 `make-world.sh` 建置好的東西裝進 `/opt/wireos` 並啟動，
   聽在 127.0.0.1:8080，給 reverse proxy 用，以系統使用者 `wireos` 執行，第一次安裝時會自動建立這個使用者。再執行一次就是升級：每次安裝都是一個獨立的版本，
   保留最近 3 個，所以可以用 `--rollback` 回到上一版：

   ```sh
   sudo ./scripts/install-world.sh
   sudo ./scripts/install-world.sh --rollback   # 回到上一版
   ./scripts/install-world.sh --versions        # 列出保留的版本
   sudo ./scripts/install-world.sh --rollback v0.8.0   # 回到其中一個版本
   ```

2. **給它模型的 key**：如果需要 app 底下的 prompt 欄位和生成 app，
   就把 [OpenRouter](https://openrouter.ai/) 的 key 放進
   `/opt/wireos/etc/openrouter.toml`，再重新啟動服務。這個檔案由安裝時建立，
   內容是空的，屬於 root，mode 600。服務只在啟動時讀取它；沒有 key，
   系統就在沒有模型的情況下執行。升級和 rollback 都會保留它，安裝也從不複製
   checkout 裡的 key：

   ```sh
   sudoedit /opt/wireos/etc/openrouter.toml    # api_key = "sk-or-v1-..."
   sudo systemctl restart wireos
   ```

3. **操作服務**：用 `systemctl` 控制，用 `journalctl` 看 log：

   ```sh
   sudo systemctl stop wireos                 # 停止伺服器和所有 app
   sudo systemctl start wireos
   sudo systemctl disable --now wireos        # 停止，開機時也不再啟動
   sudo systemctl enable --now /opt/wireos/system/wireos.service
   journalctl -u wireos -f                    # 伺服器和 app 的 log
   ```

服務受強化過的 `systemd` unit 限制。`./scripts/install-world.sh --print` 會列出它要執行的每一個指令，
但不會真的執行。`sudo ./scripts/uninstall-world.sh` 會移除服務和 `/opt/wireos`，只留下使用者，要移除它請用 `sudo userdel wireos`。

[建置與執行 WireOS](../../building-and-running.md#installing) 有詳細說明。

服務的 log 就是 journal：包括伺服器、每個 launcher service 和每個 app，記錄每個
app 何時啟動和停止、怎麼放進 sandbox、為什麼停止，以及用了多少資源。

```sh
journalctl -u wireos -f                    # 即時顯示
journalctl -u wireos -b                    # 這次開機以來
journalctl -u wireos --since "1 hour ago"  # 最近一小時
journalctl -u wireos | grep 'app Terminal' # 單一 app
```

### 從另一台機器開啟

伺服器聽在 `127.0.0.1:8080`，所以只有它所在的那台機器連得到。要從另一台機器開啟，
最簡單的方法是 SSH tunnel，把本機的 port 轉送到伺服器的 port：

```sh
ssh -N -L 8080:localhost:8080 user@host
```

`ssh` 執行期間，在那台機器上開啟 <http://localhost:8080/>。

如果要用自己的網域名稱、透過 HTTPS 提供服務，可以在前面放
[Caddy](https://caddyserver.com/)，它會自己取得並更新憑證。先把 DNS 名稱（例如
`wireos.example.com`）指向這台機器，在防火牆開放 port 80 和 443，然後：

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

之後 `https://wireos.example.com/` 就會開啟 launcher。目前還沒有登入功能：任何能開啟
這個頁面的人，都會在這台機器上執行 app，每個 app 各自在沙箱裡。
[Serving it over HTTPS](../../building-and-running.md#serving-it-over-https)
逐行說明這份設定。`encode` 會壓縮傳送的內容，包括 display 的
WebAssembly，大約只剩四分之一。第一段設定把 Caddy 的 admin API 從本機的 loopback
移到 Unix socket，因為任何連得到它的人都能換掉整份設定；第一次要用 `restart`，因為
`reload` 已經會去連那個 socket，之後就能用 `reload`。如果 Caddy 已經在服務其他網站，
加上這段後用
`sudo -u caddy caddy reload --config /etc/caddy/Caddyfile --address 127.0.0.1:2019`
載入一次。

### macOS（Outdated）

這些步驟已經有一段時間沒試過。內容依照目前 script 的行為寫成，但可能仍有遺漏。

安裝 Xcode command line tools 來取代那些 `apt` 套件，其中包含 `git` 和 C 編譯器；
`bubblewrap` 和 `podman` 不需要，在 macOS 上也無法執行。接著和 Linux 上一樣，安裝
Rust、它的 WebAssembly target 和 `wasm-bindgen` CLI：

```sh
xcode-select --install
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.130
```

Rust 請用 `rustup` 安裝，不要用 `brew install rust`：Homebrew 的 Rust 不含
`rustup`，所以無法加入 WebAssembly target，網頁顯示端也就建置不出來。
`make-world.sh` 會自己下載 macOS 版的 Bun。

建置時不含 ports，啟動 server 時不套用資源限制，因為 macOS 沒有 cgroup，也沒有
`systemd` 可以提供：

```sh
git clone https://github.com/wireos-dev/wireos
cd wireos
./scripts/make-world.sh --without-ports
WIREOS_LIMITS=none ./scripts/start-world.sh
```

macOS 上也沒有 `bubblewrap`，所以 launcher service 在那裡啟動 app 時既沒有沙箱，也
沒有資源限制。拿來開發沒問題，但不適合用於正式環境。ports（例如 Terminal）是放在
container image 裡的 Linux 軟體，需要沙箱才能啟動，所以在那裡不會建置，也打不開。

### 指令

| 指令 | 作用 |
|---|---|
| `./scripts/make-world.sh` | 把 `world.lock` 所鎖定的系統建置到 `out/`。如果 `world/` 底下有 checkout 和 lock 不一致，就會停下來 |
| `./scripts/make-world.sh --local` | 照 `world/` 底下各個 checkout 目前的樣子建置，包含你的修改 |
| `./scripts/make-world.sh --force` | 先詢問，再把各個 checkout 重設為 lock 所鎖定的版本，然後建置 |
| `./scripts/make-world.sh --without-ports` | 不建置 ports，用於沒有 `podman` 的機器。這樣 ports（例如 Terminal）就打不開 |
| `./scripts/make-ports.sh linux-ports/ghostty` | 只建置一個 port，這裡是 Terminal，不建置其他東西。`--list` 會顯示每個 port，以及它的 image 是否 up to date |
| `./scripts/start-world.sh` | 在 `127.0.0.1:8080` 啟動 `out/` 裡 build 好的伺服器，放在它自己的 cgroup 裡，直到被停止。`--listen ADDRESS` 指定位址，`--demo` 照公開 demo 的方式執行；沒有 `systemd` 的地方，用 `WIREOS_LIMITS=none` 在沒有資源限制的情況下啟動 |
| `./scripts/status-world.sh` | 顯示每個 repository 的狀態：分支、commit、是否與 lock 一致，以及有變更的檔案。加上 `--fetch` 會先從 GitHub fetch |
| `./scripts/check-world.sh` | 執行每個 repository 的所有檢查。需要先 `cargo install --locked cargo-deny` |
| `./scripts/bump-world.sh` | 把 `world.lock` 更新到 GitHub 上最新的 commit，執行檢查，然後 commit |
| `./scripts/release-world.sh 0.3.0` | 執行檢查後，把每個 repository 都設為該版本並打上 `v0.3.0` 這個 tag，然後 push |
| `./scripts/make-clean.sh` | 移除 `out/`，也就是所有建置產物；如果有伺服器正從那裡執行，或那裡某個 port 的原始碼有未儲存的工作，則不移除 |
| `./scripts/make-distclean.sh` | 連 `world/` 也一併移除；如果那裡有工作成果會因此遺失，則不移除 |
| `sudo ./scripts/install-world.sh` | 把 `out/` 裡的系統安裝到 `/opt/wireos`，成為服務 `wireos`，或升級它。`--listen ADDRESS` 指定位址，`--demo` 照公開 demo 的方式執行 |
| `sudo ./scripts/uninstall-world.sh` | 移除服務和 `/opt/wireos`，留下使用者 `wireos` |

要修改 ViewWire 或某個 app，請在 `world/` 底下它的 checkout 裡動手，用
`make-world.sh --local` 測試修改的結果，再從那裡 push。
[建置與執行 WireOS](../../building-and-running.md) 有更詳細的說明，也說明了如何透過
HTTPS 提供這套系統。

## 授權

[MIT](../../../LICENSE)

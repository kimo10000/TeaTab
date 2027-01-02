# TeaTab

This is the long-term specification. Milestones 1 through 6 passed owner review. Work on **Milestone 7 only**. The following decisions supersede the original roadmap below.

- Prioritize security and user data, website compatibility, responsiveness, memory and then features.
- Target Windows 10 and 11 with WebView2 Evergreen. Use `webview2-com` and `windows` directly. Draw native controls with Win32 and Direct2D. Use separate popup windows for overlays. No Wry, egui or UI WebViews.
- Use one environment per profile. Create a page view only when needed. Keep SmartScreen, standard sandboxing and the default user agent. Disable web messaging and host objects. No injected globals.
- Windows owns the default-browser choice. Register the app and open Settings when that feature is implemented. Never edit UserChoice.
- Performance figures below express aspirations. Set targets after collecting results on Windows.

## Delivery sequence

1. Window, address bar, navigation, tabs, whole-process memory display, Windows verification and comparable Edge measurements. Stop for review.
2. Warm, suspended, unloaded and lazy states, LRU eviction, budgets and modes. Document state lost on unload.
3. History, bookmarks, downloads, session and crash recovery, private windows, permissions, password saving and settings. Include a single per-user Windows setup EXE at the owner’s request.
4. Ship starter ad and tracker blocking, exceptions and measurements in the first single-installer GitHub release.
5. Complete the remaining filter work with optional subscriptions, updates, local imports, limited cosmetic rules and cost measurements. Compare prediction with ordinary LRU on the same switches. Change live eviction only after a meaningful measured win.
6. Polish the installer, add the app updater, signing and full benchmarks.
7. Build the native task manager from section 7. Start with live process totals, lifecycle and protection states, and switching to a selected tab. Add guarded lifecycle controls and interaction timing in subsequent increments. Leave estimates unavailable until they can be measured reliably.

---

Build a production-quality, lightweight web browser for Windows 10 and Windows 11 using Rust, with memory efficiency, responsiveness, privacy, and intelligent resource management as its primary objectives.

The browser should compete with Chrome, Edge, Brave, and Firefox in everyday usability while consuming significantly fewer system resources where technically achievable.

Research the architecture and available libraries before implementation. Make independent engineering decisions when a better solution exists.

# 1. Technology Stack

Preferred technologies:

- Rust Stable (latest compatible edition)
- Tao for window management
- Wry + Microsoft Edge WebView2 Evergreen for rendering
- webview2-com for advanced WebView2 controls
- Native Win32 or egui for browser UI
- SQLite through rusqlite for persistent storage
- Serde + TOML for configuration
- adblock-rust for integrated content blocking
- Windows API for resource monitoring

Avoid Electron, unnecessary JavaScript frameworks, excessive dependencies, and additional WebViews for browser interface components.

Evaluate alternative libraries when they provide measurable improvements.

# 2. Core Architecture

Implement a modular architecture with independent components for:

- Browser core
- Rendering engine abstraction
- Tab management
- Memory management
- Resource monitoring
- Navigation
- Session management
- Download management
- History and bookmarks
- Content blocking
- Settings
- User interface
- Predictive tab management
- Crash recovery

Avoid unnecessary cloning, allocations, polling, background threads, and global mutable state.

Use event-driven programming, lazy initialization, explicit resource cleanup, and efficient ownership patterns.

Share one WebView2 environment across compatible tabs within the same browsing profile.

Maintain browser sandboxing and site isolation.

# 3. Intelligent Tab Management

Design tabs independently from their rendering instances.

Implement the following lifecycle states:

ACTIVE
- Currently visible and fully interactive.
- Normal rendering and execution priority.

WARM
- Recently accessed.
- Immediately available for switching.
- Reduced unnecessary background activity.

SUSPENDED
- Hidden WebView.
- Use WebView2 TrySuspend and Resume APIs.
- Minimize CPU and memory consumption.
- Preserve page state where supported.

UNLOADED
- Completely destroy the WebView instance.
- Retain lightweight tab metadata.
- Restore the page when selected.
- Preserve recoverable navigation and scroll information where supported.

LAZY
- A tab that has never been rendered.
- Create its WebView only when selected.

Never assume that suspension releases all allocated memory.

Prevent automatic unloading of tabs containing:

- Unsaved forms or user edits
- Active audio or video
- Video conferences
- Active uploads
- Downloads that depend on the page
- Screen sharing
- Camera or microphone activity
- User-protected websites

Use conservative behavior when activity cannot be determined reliably.

# 4. Adaptive Memory Manager

Implement a centralized memory manager that monitors:

- Total physical RAM
- Available system RAM
- System memory pressure
- Browser private working set
- Browser private committed memory
- WebView2 process consumption
- CPU usage
- Tab activity
- Tab restoration costs

Account for the entire browser process tree, including WebView2 subprocesses.

Implement an adaptive eviction algorithm combining:

- Least Recently Used (LRU)
- Least Frequently Used (LFU)
- Tab recency
- Access frequency
- Estimated memory savings
- Restoration cost
- User interaction patterns
- System memory pressure

Prefer suspending and unloading low-priority tabs.

Use hysteresis and cooldown periods to prevent repeated unloading and reloading.

Allow users to configure a soft RAM budget:

- 512 MB
- 1 GB
- 2 GB
- 4 GB
- Custom
- Automatic

If the budget cannot be achieved safely, report the actual consumption instead of terminating active pages.

Never artificially manipulate memory statistics through forced working-set trimming or similar techniques.

# 5. Predictive Tab Management

Implement an optional lightweight prediction system that learns local tab-switching behavior.

Start with:

- Adaptive LRU
- Transition probability matrices
- Markov chains
- Frequency and recency weighting

Predict which tabs are most likely to be accessed next.

Keep frequently revisited tabs warm and prioritize unlikely-to-be-used tabs for suspension.

Do not introduce large machine learning frameworks, neural networks, cloud inference, or external AI APIs.

All learning must happen locally.

Enable predictive behavior by default only if benchmarks demonstrate meaningful improvements over conventional eviction algorithms.

# 6. Performance Modes

Implement four configurable modes.

ECO
- Aggressive suspension and unloading
- Minimal background activity
- No speculative page loading
- Maximum resource savings

BALANCED
- Adaptive memory management
- Predictive tab retention
- Balanced responsiveness and consumption

PERFORMANCE
- More warm tabs
- Faster switching
- Less aggressive unloading

CUSTOM
- Configurable RAM budget
- Maximum warm tabs
- Suspension timeout
- Unloading timeout
- Protected websites
- Background activity permissions

# 7. Integrated Resource Monitor

Create a built-in browser task manager accessible through Shift + Escape.

Display:

- Total browser RAM
- Private working set
- Private committed memory
- CPU consumption
- Process count
- Tab lifecycle states
- Time since last interaction
- Estimated memory consumption per tab where available
- Estimated memory saved
- Current performance mode

Provide actions to:

- Suspend a tab
- Unload a tab
- Resume a tab
- Protect a tab
- Unload all eligible inactive tabs

Clearly identify estimates and shared-process memory. Never fabricate per-tab measurements.

# 8. Browser Features

Implement functional browser essentials:

- Multiple tabs
- Multiple windows
- Address and search bar
- Search engine selection
- Back and forward navigation
- Refresh and hard refresh
- Stop loading
- Bookmarks and folders
- Browsing history
- Download manager
- Private browsing
- Session restoration
- Crash recovery
- Pinned tabs
- Recently closed tabs
- Tab groups
- Tab search
- Find in page
- Zoom controls
- Fullscreen mode
- Context menus
- Drag-and-drop tab reordering
- Website permissions
- Developer tools
- Default browser registration
- Keyboard shortcuts
- Import and export bookmarks

Restore previous sessions lazily instead of loading every website simultaneously.

# 9. Integrated Ad Blocking

Implement native content blocking using adblock-rust.

Support:

- EasyList
- EasyPrivacy
- Custom filter lists
- Per-site exceptions
- Tracker blocking
- Cosmetic filtering where supported
- Automatic filter updates
- Blocked request statistics

Measure the memory overhead of filter lists.

Avoid loading unnecessary filtering resources.

# 10. UI/UX Design

Create an original, polished, minimalist desktop interface.

Design philosophy:

- Modern Windows 11 aesthetics
- Compact vertical footprint
- Native-feeling controls
- Rounded corners
- Subtle animations
- High-quality vector icons
- Consistent spacing
- Smooth tab transitions
- Dark and light themes
- System theme synchronization
- Optional vertical tabs
- Optional compact mode
- Customizable toolbar
- Frameless window with proper native window behavior
- High-DPI support

Visually distinguish suspended and unloaded tabs.

Include an optional memory consumption indicator in the toolbar.

Create a lightweight native New Tab page containing:

- Search bar
- Frequently visited websites
- Favorite shortcuts
- Optional clock
- Memory usage summary

Avoid excessive blur, continuous animations, unnecessary GPU rendering, and computationally expensive visual effects.

The interface should look like a finished commercial browser.

# 11. Privacy and Security

Requirements:

- No telemetry by default
- No advertisements
- No mandatory accounts
- No unnecessary network requests
- No background services after exit
- Local-first storage
- Isolated private browsing sessions
- Secure website permissions
- Certificate validation
- Secure download handling
- Protection against malicious navigation
- Strict isolation between websites and privileged Rust APIs
- No unrestricted native IPC exposed to websites
- Preserve Chromium sandboxing and site isolation
- Use the Evergreen WebView2 runtime for security updates

Never disable browser security features to improve benchmarks.

Document WebView2 compatibility limitations, including embedded authentication restrictions.

Do not bypass authentication provider restrictions.

# 12. Engineering Performance Targets

Treat these as measurable optimization goals, not guaranteed results.

- Idle private working set below 100 MB
- Idle CPU usage below 1%
- Warm tab switching below 100 ms
- At least 20% lower memory consumption than Chrome in representative active browsing workloads
- At least 50% lower memory consumption in workloads containing many inactive tabs
- Minimal memory growth after repeated tab creation and destruction
- Zero unnecessary processes remaining after exit
- Minimal installer size

Prioritize actual resource savings and responsiveness over misleading benchmark numbers.

# 13. Automated Benchmarking

Create a reproducible benchmarking suite using PowerShell or Rust.

Compare against installed versions of:

- Google Chrome
- Microsoft Edge
- Brave
- Firefox

Benchmark scenarios:

- Cold startup
- Warm startup
- Empty browser
- 1 active tab
- 5 active tabs
- 10 active tabs
- 20 active tabs
- 50 mixed-state tabs
- 100 mostly inactive tabs
- Video playback
- Heavy JavaScript applications
- Repeated tab opening and closing
- Extended idle sessions
- Session restoration
- Memory pressure
- Tab restoration latency

Measure:

- Private working set
- Private committed memory
- CPU usage
- GPU usage where available
- Startup time
- Page loading time
- Tab switching latency
- Restoration latency
- Process count
- Memory retention

Use identical websites, clean isolated profiles, equivalent settings, and repeated measurements.

Separate fully loaded benchmarks from memory-saving benchmarks.

Export results as JSON, CSV, and Markdown.

Never publish invented benchmark results.

# 14. Release Optimization

Evaluate and benchmark:

- Link-time optimization
- Codegen units
- Symbol stripping
- Dependency reduction
- Alternative allocators
- Lazy resource initialization
- Event-driven rendering
- Efficient database access
- Resource caching
- Release binary size optimization

Select optimizations based on actual measurements.

# 15. Development Workflow

Implement the project in phases.

Phase 1 — Core Prototype
- Native window
- Address bar
- Navigation
- Multiple tabs
- Shared WebView2 environment
- Initial resource monitoring
- Baseline benchmarks

Phase 2 — Memory Management
- Tab lifecycle
- Suspension
- Unloading
- Lazy restoration
- Adaptive eviction
- RAM budgets
- Performance modes

Phase 3 — Browser Essentials
- History
- Bookmarks
- Downloads
- Private browsing
- Session recovery
- Settings
- Content blocking

Phase 4 — Advanced Intelligence
- Predictive tab management
- Resource monitor
- Automatic performance adaptation

Phase 5 — Polish and Release
- Complete UI/UX
- Performance optimization
- Security review
- Automated tests
- Windows installer
- Documentation

# 16. Reference Projects

Study the architecture, documentation, and optimization techniques of:

- https://github.com/Hansolox80/gunwale
- https://github.com/tauri-apps/wry
- https://github.com/tauri-apps/tao
- https://github.com/servo/servo
- https://github.com/brave/adblock-rust
- https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/performance

Use these projects for technical research. Create an original implementation and respect dependency licenses.

# 17. Final Deliverables

Provide:

- Complete Rust source code
- Modular project structure
- Cargo.toml and Cargo.lock
- Windows x64 release executable
- Windows EXE installer
- Automated build scripts
- Automated benchmark scripts
- Unit and integration tests
- README.md
- ARCHITECTURE.md
- SECURITY.md
- BENCHMARKS.md
- CHANGELOG.md
- Third-party license documentation
- GitHub Actions Windows build workflow

Run cargo fmt, cargo clippy, cargo test, and cargo build --release.

Resolve compilation errors and implementation defects.

Do not leave nonfunctional buttons, fake statistics, simulated features, or placeholder implementations in the finished application.

Clearly document any features that could not be implemented or tested because of technical or environment limitations.

The primary engineering objective is to minimize the total cost of maintaining an open browsing session while preserving website compatibility, security, responsiveness, and user data.

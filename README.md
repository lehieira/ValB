# VALB — Valorant Safe Max-FPS Optimizer

Công cụ tối ưu hóa hiệu năng và độ trễ cho **Valorant** trên Windows (100% thân thiện với **Riot Vanguard**, không can thiệp tiến trình hay tệp thực thi của game), bao gồm:

- **Ứng dụng Desktop Native bằng Rust (`valb-ui/`)**: Giao diện chuẩn **Windows 11 Fluent Design 2** (Win32 DWM Dark Titlebar, Settings Cards, Toggle Switches, Score Ring, 0% overhead sau khi mở game).
- **Bộ PowerShell Toolkit (`*.ps1`, `lib/`, `tests/`)**: Tối ưu tự động cấp User / Administrator và khôi phục nguyên trạng (`revert-all.ps1`) kèm bộ kiểm thử tự động.

---

## Tính năng chính (Vanguard-Safe)

1. **Tối ưu cấp User (không cần quyền Admin)**
   - Cấu hình `GameUserSettings.ini` (hỗ trợ tùy chọn khóa Read-Only sau khi chốt cấu hình).
   - Bật Windows Game Mode và ưu tiên GPU hiệu năng cao qua DirectX UserGpuPreferences.
   - Tắt Fullscreen Optimizations & bật High DPI Aware (`HKCU\...\AppCompatFlags\Layers`).
   - Dọn cache người dùng an toàn (`webcache*`, `Logs`, `Crashes`) với guard whitelist nghiêm ngặt, tuyệt đối không chạm vào `Config` hay thư mục cài game.

2. **Tối ưu cấp Hệ thống (Administrator)**
   - Tinh chỉnh **MMCSS Gaming Scheduler** và **CPU Priority** cho Valorant.
   - Tắt **Power Throttling** (`PowerThrottlingOff = 1`).
   - Tùy chọn điều chỉnh dịch vụ nền (`SysMain`, `WSearch`).

3. **Tiện ích Trước trận & Khôi phục 1-Click**
   - **Boost & Mở Valorant**: Hạ ưu tiên tiến trình nền đã chọn, khởi chạy chính thống qua `RiotClientServices.exe` rồi tự đóng app để giữ 0% overhead.
   - **Tự động sao lưu & Rollback**: Lưu snapshot trạng thái gốc vào `backups/` (bị bỏ qua bởi Git) để khôi phục 100% bất kỳ lúc nào.

---

## Cấu trúc dự án

```text
.
├── valb-ui/                        # Ứng dụng Desktop Rust (eframe/egui + Win32 DWM)
│   ├── src/
│   │   ├── core/                   # Logic tối ưu, telemetry, backup/rollback
│   │   └── ui/                     # Giao diện Windows 11 Fluent Design 2
│   ├── assets/                     # Icon (.ico, .png) & Windows resource (.rc)
│   ├── tests/                      # Integration & unit tests (Rust)
│   ├── Cargo.toml
│   └── Cargo.lock
├── lib/
│   └── ValorantOptimizer.psm1      # Module PowerShell lõi
├── tests/
│   └── ValorantOptimizer.Tests.ps1 # Bộ test kiểm chứng PowerShell
├── apply-user-optimizations.ps1    # Áp dụng tối ưu cấp User
├── apply-admin-optimizations.ps1   # Áp dụng tối ưu cấp Administrator
├── revert-all.ps1                  # Khôi phục toàn bộ cấu hình về mặc định
└── VALORANT_FPS_CHECKLIST.md       # Hướng dẫn tinh chỉnh In-Game, NVIDIA & BIOS
```

---

## Cách biên dịch & chạy từ mã nguồn

### 1. Biên dịch ứng dụng Rust (`valb-ui`)
Yêu cầu: **Rust toolchain** (khuyến nghị `x86_64-pc-windows-gnu` hoặc `x86_64-pc-windows-msvc`).

```powershell
cd valb-ui
cargo test
cargo build --release
```

File thực thi sau khi build nằm tại `valb-ui\target\release\valb-optimizer.exe` (tối ưu kích thước bằng `opt-level = "s"`, `lto = true`, `strip = true`).

### 2. Chạy bộ PowerShell Scripts (tùy chọn)
```powershell
# Tối ưu cấp User
powershell -ExecutionPolicy Bypass -File .\apply-user-optimizations.ps1

# Tối ưu cấp Administrator (chạy trong PowerShell quyền Admin)
powershell -ExecutionPolicy Bypass -File .\apply-admin-optimizations.ps1

# Khôi phục toàn bộ về trạng thái trước tối ưu
powershell -ExecutionPolicy Bypass -File .\revert-all.ps1
```

---

## Lưu ý phát hành & an toàn
- File nhị phân `*.exe` và thư mục `backups/` được loại trừ khỏi Git qua `.gitignore`; bản build sẵn nên được đính kèm trong mục **GitHub Releases**.
- Luôn kiểm tra quyền **Administrator** chỉ khi cần áp dụng hoặc hoàn tác mục tối ưu cấp hệ thống.

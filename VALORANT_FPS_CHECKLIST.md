# Checklist Tối Ưu Max FPS & 1% Low Valorant (Cấu Hình Riêng Của Máy Bạn)

Tài liệu này được thiết kế bám sát phần cứng đo thực tế trên máy:
- **CPU**: Intel Core **i5-13400F** (6P-core / 12 luồng, E-core đang tắt trong BIOS)
- **GPU**: **NVIDIA GeForce RTX 2080 SUPER** (PCIe 3.0 x16, Driver `621.40`)
- **RAM**: **32GB (2x16GB Corsair DDR4 3200 MT/s Dual Channel — DIMMA2 & DIMMB2)**
- **Mainboard**: **MSI PRO B760M-A WIFI DDR4** (BIOS `1.J0`)
- **Ổ cứng**: **Samsung 970 EVO Plus 1TB NVMe** (`E:` chứa Valorant)
- **Màn hình**: **AOC 240Hz** (`1920x1080@240Hz`, chơi in-game `1440x1080` Fullscreen)
- **HĐH**: **Windows 10 Pro (Build 19045 — ReviOS)**, Power Plan `Revision - Ultra Performance`, `VBS = Off`, `GameDVR = Off`.

---

## 1. Bước Tiếp Theo Quan Trọng Nhất: Chạy Script Cấp Administrator

Phần tối ưu cấp User (`GameUserSettings.ini`, Windows Game Mode, DirectX High Performance GPU) **đã được áp dụng** và sao lưu tại `D:\VALB\backups\`.

Để hoàn tất phần tối ưu cấp hệ thống (**MMCSS Gaming Scheduler**, **CPU Priority = High** cho Valorant, chuyển **SysMain** và **Windows Search** sang `Manual`):

1. Mở **Start** -> gõ `PowerShell` -> chuột phải **Windows PowerShell** -> chọn **Run as administrator**.
2. Chạy lệnh:
   ```powershell
   powershell -ExecutionPolicy Bypass -File "D:\VALB\apply-admin-optimizations.ps1"
   ```
   *(Nếu muốn giữ `SysMain` và `WSearch` không đổi, thêm cờ `-SkipServices` ở cuối lệnh).*
3. **Khởi động lại máy (Restart)** để MMCSS và thay đổi dịch vụ có hiệu lực hoàn toàn.

### Khôi phục 100% về trạng thái ban đầu (khi cần)
Mở PowerShell quyền Administrator và chạy:
```powershell
powershell -ExecutionPolicy Bypass -File "D:\VALB\revert-all.ps1"
```

---

## 2. Cài Đặt Trong Game (Valorant UE5)

Valorant trên cấu hình **i5-13400F + RTX 2080 SUPER** bị giới hạn chủ yếu bởi **CPU (CPU-bound)**, vì vậy cài đặt cần giảm tối đa gánh nặng draw-call và tối ưu độ trễ:

| Mục trong Settings -> Video | Khuyến nghị | Lý do kỹ thuật |
| :--- | :--- | :--- |
| **Display Mode** | **Fullscreen** (`PreferredFullscreenMode=0`) | Đang chuẩn; kết hợp ReviOS `GameDVR_FSEBehaviorMode=2` cho Exclusive Fullscreen độ trễ thấp nhất. |
| **Multithreaded Rendering** | **ON** (Bắt buộc) | **Quan trọng nhất!** Tận dụng toàn bộ 6P/12T của i5-13400F; tắt mục này mất 30–50% FPS. |
| **NVIDIA Reflex Low Latency** | **On + Boost** (hiện đang là `2` — chuẩn) | Giảm tối đa render queue & ép GPU giữ xung cao khi game CPU-bound. |
| **Limit FPS Always** | **Off** (để test Max FPS) hoặc **Cap 300–400** | Nếu muốn Max FPS cao nhất: để Off. Nếu muốn **1% Low mượt tuyệt đối & khung hình đều trên màn 240Hz**: thử cap 360 hoặc 480 trong lúc bắn thực tế. |
| **Material / Texture / Detail / UI Quality** | **Low / Low / Low / Low** (đang chuẩn) | Giảm draw calls cho CPU và hiệu ứng gây nhiễu tầm nhìn. |
| **Vignette / VSync / Bloom / Distortion / Cast Shadows** | **All Off** | Tránh thêm latency và hiệu ứng thừa khi combat nhiều smoke/ability. |
| **Anti-Aliasing** | **None** (hiện đang `0`) | Tối đa FPS; nếu thấy răng cưa quá khó nhìn xa có thể thử `MSAA 2x` (RTX 2080S dư sức gánh gần như không tụt Max FPS). |
| **Anisotropic Filtering** | **4x hoặc 8x** (hiện đang `16x`) | Giữ sàn/tường nghiêng sắc nét nhìn chân địch dễ hơn mà hầu như không ảnh hưởng CPU. |
| **Improve Clarity / Experimental Sharpening** | **Off** | Tốn GPU/post-process không cần thiết trên độ phân giải `1440x1080`. |

> **Lưu ý về `GameUserSettings.ini` trên UE5**: Một số bản patch Valorant có thể tự ghi đè `[ScalabilityGroups]` ngược về `3` khi đóng/mở game. Sau khi vào game chốt xong độ phân giải/Video Settings, nếu bạn thấy file tự bị đổi lại thành `3`, hãy đóng game và chạy lại lệnh khóa chỉ đọc:
> ```powershell
> powershell -ExecutionPolicy Bypass -File "D:\VALB\apply-user-optimizations.ps1" -LockReadOnly
> ```
> *(Khi muốn đổi lại độ phân giải trong game sau này, chỉ cần bỏ tích Read-Only của file hoặc chạy `revert-all.ps1`.)*

---

## 3. Tối Ưu NVIDIA Control Panel (Riêng cho RTX 2080 SUPER)

Chuột phải màn hình Desktop -> **NVIDIA Control Panel** -> **Manage 3D Settings** -> tab **Program Settings** -> chọn **VALORANT (`VALORANT-Win64-Shipping.exe`)**:

| Thiết lập | Giá trị khuyến nghị | Ghi chú |
| :--- | :--- | :--- |
| **Low Latency Mode** | **Off** | **Rất quan trọng:** Vì trong game đã bật **NVIDIA Reflex (On + Boost)**, Reflex sẽ ưu tiên quản lý pipeline trực tiếp. Bật Low Latency Mode Ultra cùng lúc dễ gây xung đột frame-pacing. |
| **Power management mode** | **Prefer maximum performance** | Giữ xung boost ổn định (chỉ đặt trong Program Settings cho Valorant để ngoài desktop GPU vẫn mát và tiết kiệm điện; hiện GPU của bạn đang idle 54W ở P0 vì có thể Global Setting đang đặt Maximum Performance). |
| **Preferred refresh rate** | **Highest available** | Bảo đảm luôn chạy đúng **240Hz** trên màn AOC. |
| **Texture filtering - Quality** | **High performance** | Giảm tải lọc texture. |
| **Texture filtering - Trilinear optimization** | **On** | Tăng hiệu năng lọc texture. |
| **Threaded optimization** | **On** | Hỗ trợ driver NVIDIA đa luồng tốt hơn với i5-13400F. |
| **Vertical sync** | **Off** | Tránh khóa khung hình và thêm input lag. |
| **Shader Cache Size** *(ở tab Global Settings)* | **10 GB** hoặc **Unlimited** | Tránh tình trạng cache bị đầy khiến UE5 phải biên dịch lại shader gây khựng giữa trận. |

- Kiểm tra thêm mục **Adjust desktop size and position**: Chọn **No scaling** (hoặc **Full-screen** nếu chơi `1440x1080` stretched), mục *Perform scaling on*: ưu tiên **Display** (nếu màn AOC hỗ trợ 240Hz mượt) hoặc **GPU** nếu bị giới hạn tần số quét.
- Kiểm tra **Change resolution**: Xác nhận Refresh rate đang là **240Hz** và Output color depth = **8 bpc**, Output dynamic range = **Full**.

---

## 4. Kiểm Tra BIOS Mainboard MSI PRO B760M-A WIFI DDR4

Nhấn `Del` khi khởi động máy vào BIOS MSI (nhấn `F7` sang **Advanced Mode**) -> mục **OC (Overclocking)**:

1. **CPU Cooler Tuning (Rất dễ bị bóp FPS trên i5-13400F!)**:
   - Mặc định nhiều main MSI đặt `Boxed Cooler (65W)` khiến i5-13400F bị tụt xung mạnh (Power Limit Throttling) sau vài chục giây tải nặng.
   - Nếu bạn đang dùng tản khí tháp hoặc tản nước AIO (nhiệt độ khi chơi game `< 75°C`), hãy chuyển sang **Tower Air Cooler** hoặc **Water Cooler** (hoặc mở PL1/PL2 lên 120W–150W) để 6 nhân P-core giữ trọn mức **4.1 GHz all-core** ổn định suốt trận đấu.
2. **XMP Profile**:
   - Kiểm tra nhanh đã đạt **3200 MT/s** (đã xác nhận qua Windows — giữ nguyên **Enabled**, không cần sửa).
3. **Resizable BAR (Re-Size BAR Support)**:
   - Vào **Settings -> Advanced -> PCIe/PCI Subsystem Settings** -> bật **Above 4G Decoding = Enabled** và **Re-Size BAR Support = Enabled** (lưu ý: RTX 2080 SUPER kiến trúc Turing không tận dụng ReBAR chính thức như RTX 30/40, nhưng bật `Above 4G` là tiêu chuẩn sạch trên hệ thống UEFI).
4. **Về việc E-cores đang tắt (hiện CPU chạy 6P-core / 12 luồng)**:
   - Trên **Windows 10** (không có Intel Thread Director hoàn chỉnh như Windows 11), việc **tắt E-cores trong BIOS** thực tế thường cho **1% Low ổn định hơn** và cho phép **Ring/Cache clock chạy cao hơn** (giảm độ trễ bộ nhớ đệm L3 — yếu tố ảnh hưởng trực tiếp tới FPS Valorant!).
   - Khuyến nghị: **Giữ nguyên tắt E-cores** khi chơi Valorant trên Win10, miễn là khi vào trận không mở quá nhiều app nặng (Chrome/Discord). Chỉ bật lại E-cores nếu bạn thường xuyên vừa stream OBS vừa mở hàng chục tab Chrome trong lúc bắn.
5. **CPU Features (tùy chọn nâng cao giảm micro-stutter)**:
   - `Intel C-State`: Có thể thử **Disabled** nếu gặp hiện tượng drop FPS nhẹ khi chuyển cảnh đột ngột (lưu ý máy sẽ ăn thêm ~5-10W điện lúc idle).

---

## 5. Giảm Tải Nền Thực Tế Phát Hiện Trên Máy Bạn

Kết quả đo lúc chẩn đoán cho thấy **2 ứng dụng nền đang chiếm phần lớn CPU & RAM**:
- **Vesktop (`1.69 GB RAM`, mức tiêu thụ CPU cao nhất)**:
  - Mở Vesktop -> **Settings -> Advanced** -> tắt **Hardware Acceleration** (hoặc kiểm tra nếu không stream màn hình) và tắt **Game Overlay / Rich Presence** không cần thiết.
  - Khi bắn rank nghiêm túc không voice hoặc voice nhẹ: hạn chế mở kênh có video/stream chạy ngầm.
- **Google Chrome (`3.32 GB RAM`, 16 tiến trình)**:
  - Vào `chrome://settings/system` -> **Tắt** *"Continue running background apps when Google Chrome is closed"*.
  - Vào `chrome://settings/performance` -> **Bật** *"Memory Saver"*.
  - Đóng hẳn Chrome trước khi vào trận Competitive (giải phóng >3GB RAM và loại bỏ hoàn toàn các luồng JavaScript ngầm tranh giành CPU với i5-13400F).

---

## 6. Cách Đo Kiểm Chứng FPS Trước & Sau Chuẩn Xác

1. Trong Valorant: **Settings -> Video -> Stats**, bật **Client FPS** (Text Only), **CPU Wait GPU Time**, và **Game to Render Latency**.
2. Vào **The Range** (bật bot Strafe + dùng vài skill smoke/molly) hoặc bắn 1 trận **Deathmatch** (12 người là bài test CPU nặng nhất!).
3. Theo dõi 3 chỉ số:
   - **Max / Average FPS** tăng lên rõ rệt.
   - **1% Low / độ ổn định khung hình** khi giao tranh nhiều skill (không bị tụt dưới mức 240Hz của màn hình).
   - **Nhiệt độ CPU & GPU** (dùng HWiNFO64 hoặc MSI Afterburner chỉ lúc đo, rồi tắt overlay khi bắn thật): đảm bảo CPU không vượt `85°C` và giữ ổn định ~`4.1 GHz`.

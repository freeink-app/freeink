# FreeInk 1.39.0

[Tiếng Việt](#tiếng-việt) · [All versions](https://freeink.huythedev.com/changelog.html) · [How to update](https://freeink.huythedev.com/upgrade.html)

## New in 1.39: closer ink again, and advanced info

- **Ink, scrolling and dragging follow your hand more closely.** FreeInk now reads the pen at the last moment before the screen shows the next picture. On our 60 Hz test Mac, ink shows after 25 ms instead of 32 ms. If your computer needs that time for itself, FreeInk notices and leaves it alone.
- **“Show drawing speed” is now “Show advanced info”** in **••• → Settings… → Screen**. It also shows the frames per second, the time between two frames, the slowest one, and how long FreeInk itself needs for a frame.

## Fixed in 1.38.1: steadier scrolling, closer ink, and quick E, L and V

- **The gap between two pages keeps its width while you scroll,** also when Windows shows everything at 125% or 150%. Several notches of the mouse wheel in a row now give one even movement.
- **Ink stays closer to the pen in fast strokes.** While you write, FreeInk draws a tiny bit ahead and takes it back when you stop. The finished stroke has only what you wrote. Long strokes also give the graphics card less to do.
- **Hold E, L or V, do something quickly and let go:** the tool you had before is back, even after a very short click. Pressing the key alone still chooses the tool for good.

## New in 1.38: keys for the window

- **Ctrl + W also closes FreeInk** once no tab is open. As before, it closes one tab after the other first and then shows all notes; press it there once more. On a Mac it is Command + W.
- **Command + M minimizes the window** on a Mac. On Windows, Windows key + Down does that.

## New in 1.37: turn off hardware acceleration

**If FreeInk flickers or looks wrong on your Windows computer,** go to **••• → Settings… → Screen**, turn off **Hardware acceleration** and restart FreeInk. Otherwise leave it on: it is faster. “Show drawing speed” now also names the graphics card in use.

## New in 1.36: find notes faster, and an eraser that erases at once

- **Sort your notes** by name, by the date they were changed, opened or created, or by their number of pages, and turn the order around. Use the button above the notes on the start page, or the one above the list on the left. The order that you made by dragging is still there as “My own order”.
- **The start page shows all notes, as cards or as a list.** Move the slider for more small ones or fewer large ones.
- **The partial eraser takes the ink away while you move it.** Before, it went only when you lifted the pen. One Undo still brings back the whole stroke of the eraser.
- **A shared note opens from the website.** Click “Open in FreeInk desktop” there. FreeInk comes to the front with the link filled in, and loads nothing before you click “Open note”.
- **Scrolling with the wheel is steadier** where one page ends and the next begins.

## New in 1.35: ink and pages stay closer to your hand

- **Ink follows the pen more closely, and so do pages while you scroll, drag or zoom.** FreeInk used to read the pen first and then wait for the screen. Now it waits first, so what you see is newer. On our test Mac, ink shows after 32 ms instead of 48 ms, and just as smoothly. On your computer the difference can be smaller or larger.
- **The mouse wheel moves the page smoothly** instead of in jumps. A touchpad works as before.
- **Let go of the right mouse button, E, L or V, and the tool you had before is back.** The lasso used to stay when it had caught something. You can still drag what it caught; press beside it to write on.
- **Shortcuts pressed very quickly are no longer missed,** such as Ctrl+Z from a button of a drawing tablet.

## New in 1.34.3: a clearer name for signing out

In the FreeInk Cloud window, **Stop using it on this computer** is now called **Sign out on this computer**. It does the same as before: your notes stay here and in the cloud.

## Fixed in 1.34.2: the pointer trailed the hand

The pointers **Match tool** and **Dot** now follow the mouse and the pen as closely as Cross and Arrow. FreeInk used to draw them with the page, so they were always a little late. Only a very large eraser is still drawn that way.

## Fixed in 1.34.1: files that another computer changed

- **A `.freeink` file that you open from a shared folder and also sync with FreeInk Cloud:** when another computer changed the file, FreeInk took all pages for new ones, which could give you pages twice. It now recognizes them.
- **A Word file that changed elsewhere** stays at the page you were on, instead of going back to the first.
- Export no longer opens on the start page, where it took a note that you did not see.
- A very small window can no longer close the app while you change tools or use the ruler. Word files over 512 MB are refused at once.

## New in 1.34: share a note with a link

- **Send somebody a link, and they get their own copy of the note.** Click ••• beside a note, then **Share…**. You need FreeInk Cloud for that.
- **They only need FreeInk, without an account:** ••• → **Open a shared link…**, and paste it.
- What either of you writes later stays with whoever writes it. To send your changes, choose **Update the copy**: the link stays the same.
- A link works for 7, 30 or 90 days, and you can end it at any time. All your links are in ••• → FreeInk Cloud… → **Shared links…**. Whoever opened one before keeps their copy.
- **Whoever has the link can read the note,** so send it only to people who may. The server cannot read it.

## Fixed in 1.33.1: safer sync with FreeInk Cloud

- **Deleting a page while you change another one:** FreeInk now always remembers how the other page was before. It needs that to put your writing together with what another computer wrote on the same page.
- **Deleting more than 1000 pages of a note at once** now reaches your other computers, also if FreeInk is closed halfway.
- Without FreeInk Cloud, nothing changes for you.

## New in 1.33: sort pages and notes by dragging

- **Drag a page in the sidebar to another place.** A line shows where it will be, and Undo brings it back. A drag beside the pages still scrolls the list. With a finger, the list scrolls everywhere.
- **Copy or delete a page from the sidebar.** Click ••• below the page, or right-click it.
- **The FreeInk Cloud window is easier to read.** It shows at a glance whether your notes are in the cloud and how much space is used.
- **Drag a note above or below another one.** The list keeps your order, on this computer, and new notes come first. Dragging into a folder works as before.
- The texts of the app are shorter and easier to understand, in English and Vietnamese.
- The installer for people who still have the FreeInk before 1.1 uses a new Electron without known security holes. The app itself was not affected.

## New in 1.32: open PDF and Word files from their folder

- **Right-click a PDF or Word file, choose Open with, then FreeInk**, on Windows and on Mac. The program that opens these files with a double-click stays the same.
- On Windows, open FreeInk once after the update, so that it can add itself to the list. On a computer that still has the FreeInk before 1.1, it was missing for PDFs, too.

## New in 1.31: pages in the sidebar, landscape paper

- **The sidebar shows your notes or the pages of the open note.** Click **Pages** to see a small picture of each page, and click one to go there.
- **The bar below the page is gone**, so the page has more room. Paper, page number, new page and zoom are now a few small buttons in the lower right corner.
- **Choosing paper takes fewer clicks.** All 12 kinds are in one window, for this page or for all pages. It stays open while you try them.
- **Landscape paper.** Choose Portrait or Landscape there, or when you make a new note. A page with ink further down than landscape paper reaches stays upright, so nothing is lost.
- **The pointer shows your tool:** a dot in the color and width of your pen, a ring as wide as the eraser, or a small picture of the tool. You can choose a dot, a cross or an arrow instead: **••• → Settings… → Pen and writing**.
- **Fixed: scrolling stopped for a moment and then jumped** when the second page of a PDF came into view after zooming. That pause took 35 to 51 ms on our test Mac, and now takes 2 ms.

**Update all your computers.** Up to 1.30, FreeInk shows a landscape page upright. Your ink stays as it is.

## Notes open faster since 1.30.2

- **Going to another note or tab takes 1 ms instead of 14 ms** on our test Mac. On a computer with a slow disk, the difference should be larger.
- **Word files open faster:** a short one in 27 ms instead of 36 ms, and one with a large photo in about 100 ms instead of 145 ms.
- If you have opened many Word or `.freeink` files, saving while you write takes half as long.

## Fixed in 1.30.1: a stroke right after zooming could close the app

In 1.30.0, a very quick stroke or shape on a page full of ink could close FreeInk while the page was getting sharp after zooming. The note was saved, but not that last stroke. **If you have 1.30.0, please update.**

## New in 1.30: smoother pages, fewer clicks

- **Scrolling fast stays smooth on pages full of ink.** On a page with 1,600 strokes, two frames of three came too late, and the longest took 45 ms. Now none is late, and the longest takes 10 ms. While you scroll very fast, the ink of a full page may appear in steps.
- **One click takes the eraser or the shapes.** Click again to choose the kind.
- **The keys 1 to 8 take the colors** of the toolbar, from left to right. If you pick a color with the eraser or the hand, you have your pen back at once.
- **Ctrl + F finds a note.** Type a part of its name, and Enter opens the first one.
- **A new note starts with the paper you chose last**, also after a restart.
- **Icons in the ••• menu and in the settings**, and a line between the settings.
- The colors and the width no longer run out of a window of medium size. The name of a tool that you hold with E, L or V stays beside the pointer while you draw.

## New in 1.29: your folders are the same on every computer

With FreeInk Cloud, a note now lies in the same folder everywhere. Move it, rename the folder or remove it, and your other computers follow. Folders that you made before come along by themselves after the update. If two computers move the same note, the later one gets the folder of the first. An empty folder stays on its computer until a note lies in it.

**Update all your computers.** Up to 1.28, FreeInk does not show the folders of other computers.

## New in 1.28

- **The toolbar can move into the bar at the top.** Click the button at the right end of the row of tabs: pens, colors and width now lie beside the name of the note, and the page gets the room. In a smaller window the colors open from the round button beside the tools.
- **Full screen.** Press F11, or click the four corners beside that button. Only the page and the tools stay. Press F11 again to leave. On the Mac, Control + Command + F works, too.
- **A window for the settings.** Click **••• → Settings…**, or press Ctrl + comma. Language, theme, the pen, the right mouse button, backup and sync are all there. “Check for updates” is still in the ••• menu itself.
- **You can turn the floating button off**, in the settings under “Screen”.

## New in 1.27

- **The name of the tool stands beside the pointer** while you hold E, L, V or the right mouse button. E and L take the kind you chose last. For the right button, choose it in the settings.
- **Dashed lines are easier to find.** Click the pen, the pencil or the shapes again and choose “Dashed line”. The floating button has the dashes, too.
- **Scrolling does not stop** any more where the next page begins when you have zoomed in.

## New in 1.26.0

- **Folders for your notes.** Click the folder with the plus above the list. Drag a note into a folder and out again, or use **••• → Move to folder**. Removing a folder keeps its notes.
- **A ruler that lies on the page.** Press R. Drag it by its middle, turn it by its ends or with the wheel, and draw along its sides. Everywhere else the pen writes as usual. For a straight line without the ruler, hold Shift.
- **Hold a key, let go, write on.** Hold E to erase, L to select or V to move the page. When you let go, the tool from before is back. A short press still chooses the tool.
- **The right mouse button erases while you hold it.** In the settings you can choose what it does: erase parts, erase whole strokes, or select with a free or square lasso.
- **Square lasso.** Click the lasso twice to choose it.
- **Dashed lines.** Press D, or click the dashes beside the width. This works for the pen, the pencil, shapes and what you have selected, but not in Word files.
- **15 shapes, shown as pictures**, such as axes, a cube, a right triangle, a diamond and a star.
- **12 kinds of paper**, such as school squares, narrow lines, Cornell notes and a triangle grid.

Older versions show dashed lines as whole lines. They cannot open a note from FreeInk Cloud that has one of the new kinds of paper until you update them.

New since 1.25.0: a drawing tablet writes with pressure on the Mac, and long lines in Word files keep their color.

Good to know: FreeInk 1.10.0 and older show texts in the usual font. Highlights look the same there. If you come from 1.7.0 or older, install 1.30.0 on every computer you use: versions before 1.8.0 show Word notes as blank pages, and PDF pages without the added room.

## Which download?

| Your setup | What to do |
| --- | --- |
| New on Windows 10/11 x64 | Install `FreeInk-1.39.0-setup.exe`. |
| Windows, without installing | Open `FreeInk-1.39.0-rust-windows-x64.exe` directly. |
| FreeInk 1.0.1 or older on Windows | Choose **Updates → Download update → Restart to update** in the old app to copy your notes. |
| FreeInk 1.0.1 or older from an MSI | [Back up your notes](https://freeink.huythedev.com/upgrade.html#manual), install `FreeInk-1.39.0-setup.exe` and open your backup. |
| Apple silicon Mac | Open `FreeInk-1.39.0-rust-macos-arm64.dmg` and drag FreeInk to Applications. Notes from 1.0.1 or older: [back them up](https://freeink.huythedev.com/upgrade.html#manual) first. |
| Intel Mac | Use the [1.0.1 universal build](https://github.com/freeink-app/freeink/releases/tag/v1.0.1). |
| Native 1.0.2 or newer | Check **••• → Updates** or wait for the automatic update. |

Your computer may warn you the first time: [this is what to click](https://freeink.huythedev.com/guide.html#install). FreeInk cannot open PDFs over 300 MB. PDF text export does not support emoji.

## Tiếng Việt

**Mới trong 1.39: nét mực sát tay hơn nữa, và thông tin nâng cao**

- **Nét mực, cuộn và kéo trang bám tay hơn.** FreeInk giờ đọc vị trí bút vào phút chót, ngay trước khi màn hình hiện hình mới. Trên máy Mac 60 Hz dùng để thử, nét hiện sau 25 ms thay vì 32 ms. Nếu máy của bạn cần khoảng thời gian đó, FreeInk tự nhận ra và không lấy nữa.
- **“Hiện tốc độ vẽ” đổi thành “Hiện thông tin nâng cao”** trong **••• → Cài đặt… → Màn hình**. Bảng này có thêm số khung hình mỗi giây, thời gian giữa hai khung hình, khung chậm nhất, và FreeInk mất bao lâu để vẽ một khung.

**Đã sửa trong 1.38.1: cuộn đều hơn, nét sát bút hơn, và bấm nhanh E, L, V**

- **Khoảng cách giữa hai trang giữ nguyên khi cuộn,** kể cả khi Windows phóng to màn hình 125% hay 150%. Lăn chuột nhiều nấc liên tiếp thì trang chạy đều một mạch.
- **Nét sát bút hơn khi viết nhanh.** Lúc đang viết, FreeInk vẽ trước một chút xíu và thu lại khi bạn dừng. Nét hoàn chỉnh chỉ gồm những gì bạn đã viết. Nét dài cũng đỡ tốn sức card đồ họa hơn.
- **Giữ E, L hoặc V, làm nhanh một thao tác rồi thả:** công cụ trước đó quay lại, dù chỉ là một cú chạm rất ngắn. Chỉ bấm phím thì vẫn chọn hẳn công cụ đó.

**Mới trong 1.38: phím tắt cho cửa sổ**

- **Ctrl + W đóng luôn FreeInk** khi không còn thẻ nào mở. Như trước, phím này đóng từng thẻ rồi về trang có tất cả ghi chú; bấm thêm lần nữa ở đó là đóng. Trên Mac là Command + W.
- **Command + M thu nhỏ cửa sổ** trên Mac. Trên Windows thì dùng phím Windows + mũi tên xuống.

**Mới trong 1.37: tắt được tăng tốc phần cứng**

Nếu FreeInk bị nháy hoặc hiện sai trên máy Windows của bạn, vào **••• → Cài đặt… → Màn hình**, tắt **Tăng tốc phần cứng** rồi mở lại FreeInk. Bình thường thì cứ để bật, vì nhanh hơn. “Hiện tốc độ vẽ” giờ cho biết cả card đồ họa đang dùng.

**Mới trong 1.36: tìm ghi chú nhanh hơn, tẩy tới đâu mất tới đó**

- **Sắp xếp ghi chú** theo tên, ngày sửa, lần mở gần nhất, ngày tạo hoặc số trang, và đảo ngược được. Dùng nút phía trên các ghi chú ở trang đầu, hoặc nút phía trên danh sách bên trái. Thứ tự bạn tự kéo vẫn còn, tên là “Thứ tự tự xếp”.
- **Trang đầu hiện tất cả ghi chú, dạng lưới hoặc danh sách.** Kéo thanh trượt để hiện nhiều ghi chú nhỏ hay ít ghi chú lớn.
- **Tẩy từng phần xóa ngay khi bạn di bút.** Trước đây nhấc bút lên nét mới mất. Bấm Hoàn tác một lần vẫn lấy lại cả lượt tẩy.
- **Mở ghi chú được chia sẻ ngay từ trang web.** Bấm “Mở trong FreeInk desktop” trên web, FreeInk hiện lên với liên kết điền sẵn, và chỉ tải khi bạn bấm “Mở ghi chú”.
- **Lăn chuột đều hơn** ở chỗ hết trang này sang trang kia.

**Mới trong 1.35: nét mực và trang bám tay hơn**

- **Nét mực bám đầu bút hơn, trang cũng theo tay nhanh hơn khi cuộn, kéo và phóng to.** Trước đây FreeInk đọc vị trí bút rồi mới chờ tới lượt màn hình. Giờ app chờ trước, nên hình bạn thấy mới hơn. Trên máy Mac thử nghiệm, nét hiện ra sau 32 ms thay vì 48 ms, và vẫn mượt như cũ. Máy của bạn có thể chênh ít hơn hoặc nhiều hơn.
- **Lăn chuột thì trang trượt êm** thay vì nhảy từng nấc. Bàn di chuột vẫn như trước.
- **Thả chuột phải, E, L hoặc V là về ngay công cụ trước đó.** Trước đây khi khoanh trúng nét, công cụ khoanh chọn ở lại luôn. Giờ vẫn kéo được phần vừa khoanh; bấm ra ngoài là viết tiếp.
- **Phím tắt bấm rất nhanh không còn bị lỡ,** như Ctrl+Z từ nút trên bảng vẽ.

**Mới trong 1.34.3: nút đăng xuất dễ hiểu hơn**

Trong cửa sổ FreeInk Cloud, **Ngừng dùng trên máy này** giờ gọi là **Đăng xuất trên máy này**. Nút vẫn làm việc như trước: ghi chú của bạn còn nguyên ở máy này và trên đám mây.

**Đã sửa trong 1.34.2: con trỏ chậm hơn tay**

Con trỏ kiểu **Theo công cụ** và **Chấm** giờ bám sát chuột và bút như Chữ thập và Mũi tên. Trước đây FreeInk vẽ chúng cùng với trang nên lúc nào cũng trễ một chút. Chỉ cục tẩy rất lớn vẫn vẽ theo cách cũ.

**Đã sửa trong 1.34.1: tệp được sửa ở máy khác**

- **Tệp `.freeink` nằm trong thư mục dùng chung và đồng bộ cả bằng FreeInk Cloud:** khi máy khác sửa tệp, FreeInk từng coi mọi trang là trang mới, nên có thể sinh trang trùng. Giờ app nhận ra trang cũ.
- **Tệp Word bị sửa ở nơi khác** giờ giữ nguyên trang bạn đang xem, không nhảy về trang đầu.
- Ở trang bắt đầu không còn mở được Xuất tệp, vì khi đó app lấy một ghi chú bạn không nhìn thấy.
- Cửa sổ quá nhỏ không còn làm app bị đóng khi đổi công cụ hoặc dùng thước. Tệp Word trên 512 MB bị từ chối ngay.

**Mới trong 1.34: chia sẻ ghi chú bằng liên kết**

- **Gửi liên kết cho người khác, họ sẽ có một bản sao riêng của ghi chú.** Bấm ••• cạnh ghi chú, chọn **Chia sẻ…**. Bạn cần dùng FreeInk Cloud.
- **Người nhận chỉ cần FreeInk, không cần tài khoản:** ••• → **Mở liên kết chia sẻ…** rồi dán vào.
- Sau đó ai viết gì thì chỉ người đó thấy. Muốn gửi phần mới viết, chọn **Cập nhật bản sao**: liên kết vẫn như cũ.
- Liên kết dùng được trong 7, 30 hoặc 90 ngày, và bạn gỡ lúc nào cũng được. Xem tất cả ở ••• → FreeInk Cloud… → **Liên kết đã chia sẻ…**. Ai đã mở trước đó vẫn giữ bản sao của họ.
- **Ai có liên kết đều đọc được ghi chú,** nên chỉ gửi cho người bạn muốn. Máy chủ thì không đọc được.

**Đã sửa trong 1.33.1: đồng bộ với FreeInk Cloud an toàn hơn**

- **Xóa một trang trong lúc đang sửa trang khác:** FreeInk giờ luôn nhớ trang kia trước đó ra sao. Nhờ vậy, app gộp đúng nét viết của bạn với những gì máy khác viết trên cùng trang.
- **Xóa hơn 1000 trang của một ghi chú cùng lúc** giờ sang đủ các máy khác, kể cả khi FreeInk bị đóng giữa chừng.
- Nếu bạn không dùng FreeInk Cloud thì không có gì thay đổi.

**Mới trong 1.33: kéo để sắp xếp trang và ghi chú**

- **Kéo một trang trong cột trái sang chỗ khác.** Vạch xanh cho biết trang sẽ nằm ở đâu, bấm Hoàn tác để trả lại. Kéo ở vùng trống cạnh trang thì danh sách vẫn cuộn. Dùng ngón tay thì kéo ở đâu cũng là cuộn.
- **Tạo bản sao hoặc xóa trang ngay ở cột trái.** Bấm ••• dưới trang, hoặc bấm chuột phải vào trang.
- **Cửa sổ FreeInk Cloud dễ nhìn hơn.** Nhìn qua là biết ghi chú đã lên đám mây chưa và đã dùng bao nhiêu dung lượng.
- **Kéo một ghi chú lên trên hoặc xuống dưới ghi chú khác.** Danh sách giữ thứ tự của bạn trên máy này, ghi chú mới luôn nằm trên cùng. Kéo vào thư mục vẫn như trước.
- Câu chữ trong app ngắn gọn và dễ hiểu hơn, cả tiếng Anh và tiếng Việt.
- Bộ cài cho người còn dùng bản FreeInk cũ hơn 1.1 đã chuyển sang bản Electron mới, không còn lỗ hổng bảo mật đã biết. Bản thân app không bị ảnh hưởng.

**Mới trong 1.32: mở tệp PDF và Word ngay từ thư mục**

- **Bấm chuột phải vào tệp PDF hoặc Word, chọn Mở bằng (Open with), rồi chọn FreeInk**, trên cả Windows và Mac. Khi bấm đúp, tệp vẫn mở bằng ứng dụng quen thuộc như trước.
- Trên Windows, hãy mở FreeInk một lần sau khi cập nhật để FreeInk có tên trong danh sách. Trước đây, máy còn bản FreeInk cũ hơn 1.1 thì cả tệp PDF cũng không có mục này.

**Mới trong 1.31: các trang ở cột trái, giấy ngang**

- **Cột trái hiện danh sách ghi chú hoặc các trang của ghi chú đang mở.** Bấm **Trang** để xem hình nhỏ của từng trang, bấm vào một hình để tới trang đó.
- **Bỏ thanh ở dưới** để trang giấy rộng hơn. Chọn giấy, số trang, thêm trang và phóng to thu nhỏ giờ là vài nút nhỏ ở góc dưới bên phải.
- **Chọn giấy ít thao tác hơn.** Cả 12 loại nằm trong một khung, cho trang này hoặc tất cả trang. Khung vẫn mở để bạn thử từng loại.
- **Giấy ngang.** Chọn Dọc hoặc Ngang ở khung đó, hoặc khi tạo ghi chú mới. Trang có nét nằm thấp hơn mép giấy ngang sẽ giữ khổ dọc để không mất gì.
- **Con trỏ cho biết công cụ đang dùng:** chấm đúng màu và độ dày của bút, vòng tròn rộng bằng cục tẩy, hoặc hình nhỏ của công cụ. Bạn cũng có thể đổi thành chấm, chữ thập hoặc mũi tên: **••• → Cài đặt… → Bút và nét viết**.
- **Đã sửa: đang cuộn thì khựng rồi giật** khi trang thứ hai của tệp PDF hiện ra sau khi phóng to. Trên máy Mac thử nghiệm, chỗ khựng đó mất 35 đến 51 ms, giờ còn 2 ms.

**Hãy cập nhật mọi máy của bạn.** Từ bản 1.30 trở về trước, FreeInk hiện trang ngang thành trang dọc. Nét viết vẫn giữ nguyên.

**Mở ghi chú nhanh hơn**

- **Chuyển sang ghi chú hoặc thẻ khác mất 1 ms thay vì 14 ms** trên máy Mac dùng để đo. Máy có ổ đĩa chậm thì chắc còn khác biệt nhiều hơn.
- **File Word mở nhanh hơn:** file ngắn mất 27 ms thay vì 36 ms, file có ảnh lớn mất khoảng 100 ms thay vì 145 ms.
- Nếu bạn đã mở nhiều file Word hoặc `.freeink`, việc lưu trong lúc viết chỉ mất một nửa thời gian.

**Đã sửa trong 1.30.1: viết ngay sau khi phóng to có thể làm app tự đóng**

Ở bản 1.30.0, nếu bạn chấm hay gạch một nét thật nhanh trên trang dày nét, đúng lúc trang đang nét lại sau khi phóng to, FreeInk có thể tự đóng. Ghi chú vẫn được lưu, chỉ mất nét cuối đó. **Nếu đang dùng 1.30.0, bạn nên cập nhật.**

**Mới trong 1.30: trang mượt hơn, ít phải bấm hơn**

- **Lướt nhanh vẫn mượt trên trang dày nét.** Trên trang 1.600 nét, trước đây cứ ba khung hình thì hai khung bị trễ, lâu nhất 45 ms. Giờ không khung nào trễ, lâu nhất 10 ms. Khi lướt rất nhanh, nét của trang dày có thể hiện ra dần.
- **Bấm một lần là lấy được tẩy hoặc hình dạng.** Bấm lần nữa để chọn kiểu.
- **Phím 1 đến 8 đổi màu**, theo thứ tự từ trái sang phải trên thanh công cụ. Nếu bạn chọn màu lúc đang cầm tẩy hoặc bàn tay, bút cũ trở lại ngay.
- **Ctrl + F để tìm ghi chú.** Gõ một phần tên, nhấn Enter là mở ghi chú đầu tiên.
- **Ghi chú mới dùng sẵn loại giấy bạn chọn lần trước**, cả sau khi tắt app.
- **Có icon trong menu ••• và cửa sổ cài đặt**, và có đường kẻ giữa các mục cài đặt.
- Màu và độ dày không còn bị cắt khi cửa sổ rộng vừa. Tên công cụ khi giữ E, L hoặc V nằm yên cạnh con trỏ lúc bạn vẽ.

**Mới trong 1.29: thư mục giống nhau trên mọi máy**

Khi dùng FreeInk Cloud, ghi chú giờ nằm trong cùng một thư mục ở mọi máy. Bạn chuyển ghi chú, đổi tên hoặc bỏ thư mục thì các máy khác làm theo. Thư mục bạn tạo từ trước cũng tự lên sau khi cập nhật. Nếu hai máy cùng chuyển một ghi chú, thư mục của máy gửi trước được giữ. Thư mục trống thì chỉ có trên máy đó, cho đến khi có ghi chú bên trong.

**Hãy cập nhật mọi máy của bạn.** FreeInk từ 1.28 trở về trước không hiện thư mục của máy khác.

**Mới trong 1.28**

- **Thanh công cụ gọn vào hàng trên cùng.** Bấm nút ở cuối bên phải hàng thẻ: bút, màu và độ dày chuyển lên cạnh tên ghi chú, trang giấy rộng thêm. Cửa sổ nhỏ thì bấm nút tròn cạnh các công cụ để mở phần màu.
- **Toàn màn hình.** Bấm F11, hoặc bấm hình bốn góc cạnh nút đó. Chỉ còn trang giấy và công cụ. Bấm F11 lần nữa để thoát. Trên Mac dùng được cả Control + Command + F.
- **Cửa sổ cài đặt.** Bấm **••• → Cài đặt…**, hoặc Ctrl + dấu phẩy. Ngôn ngữ, giao diện, bút, chuột phải, sao lưu và đồng bộ đều ở đó. “Kiểm tra cập nhật” vẫn nằm ngay trong menu •••.
- **Tắt được nút nổi**, trong phần “Màn hình” của cài đặt.

**Mới trong 1.27**

- **Tên công cụ hiện cạnh con trỏ** khi bạn giữ E, L, V hoặc chuột phải. E và L dùng kiểu bạn chọn gần nhất. Việc của chuột phải thì chọn trong cài đặt.
- **Nét đứt dễ tìm hơn.** Bấm lại vào bút mực, bút chì hoặc hình dạng rồi chọn “Nét đứt”. Nút nổi cũng có.
- **Cuộn không còn khựng** ở chỗ trang sau bắt đầu khi bạn đang phóng to.

**Mới từ 1.26.0**

- **Thư mục cho ghi chú.** Bấm hình thư mục có dấu cộng phía trên danh sách. Kéo ghi chú vào hoặc ra khỏi thư mục, hoặc bấm **••• → Chuyển vào thư mục**. Bỏ thư mục thì ghi chú vẫn còn.
- **Thước nằm trên trang.** Bấm R. Kéo phần giữa để di chuyển, nắm hai đầu hoặc lăn chuột để xoay, rồi vẽ dọc theo mép. Ở chỗ khác bút vẫn viết như thường. Muốn nét thẳng mà không cần thước thì giữ Shift.
- **Giữ phím, thả ra, viết tiếp.** Giữ E để tẩy, L để khoanh chọn, V để di chuyển trang. Thả ra là về lại công cụ cũ. Bấm nhanh thì vẫn chọn công cụ như trước.
- **Giữ chuột phải để tẩy.** Trong cài đặt bạn chọn được việc của nó: tẩy từng phần, xóa cả đối tượng, khoanh tự do hoặc khoanh vuông.
- **Khoanh vuông.** Bấm hai lần vào nút khoanh chọn để đổi kiểu.
- **Nét đứt.** Bấm D, hoặc nút nét đứt cạnh độ dày. Dùng được với bút, bút chì, hình và phần đang chọn, nhưng không dùng được trong tệp Word.
- **15 hình có ảnh minh họa**, như hệ trục tọa độ, hình hộp, tam giác vuông, hình thoi và ngôi sao.
- **12 loại giấy**, như ô ly, kẻ ngang hẹp, giấy Cornell và lưới tam giác.

Bản cũ hiện nét đứt thành nét liền, và chưa mở được ghi chú từ FreeInk Cloud có loại giấy mới cho đến khi được cập nhật.

Mới từ 1.25.0: bảng vẽ có lực nhấn trên Mac, và nét dài trong tệp Word giữ nguyên màu.

Cần biết: FreeInk 1.10.0 trở về trước hiện chữ bằng phông thường. Phần đánh dấu thì vẫn hiện đúng. Nếu bạn đang dùng 1.7.0 trở về trước, hãy cài 1.30.0 trên mọi máy bạn dùng: các bản trước 1.8.0 hiện ghi chú Word thành trang trắng, và hiện trang PDF mà không có chỗ trống đã thêm.

[Tải FreeInk](https://freeink.huythedev.com/?lang=vi#download) · [Cách cập nhật](https://freeink.huythedev.com/upgrade.html?lang=vi) · [Hướng dẫn sử dụng](https://freeink.huythedev.com/guide.html?lang=vi)

Lần đầu mở, máy tính có thể cảnh báo: [cần bấm vào đâu](https://freeink.huythedev.com/guide.html?lang=vi#install). FreeInk chưa mở được PDF lớn hơn 300 MB. Xuất chữ sang PDF chưa hỗ trợ emoji.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    Vi,
}

impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Language::En => "en",
            Language::Vi => "vi",
        }
    }

    pub fn from_code(code: &str) -> Self {
        if code.eq_ignore_ascii_case("vi") {
            Language::Vi
        } else {
            Language::En
        }
    }
}

pub fn tr(lang: Language, key: &str) -> String {
    if lang == Language::En {
        return key.to_string();
    }
    let mapped = match key {
        "My notes" => "Ghi chú của tôi",
        "New note" => "Ghi chú mới",
        "Double arrow" => "Mũi tên hai đầu",
        "Axes" => "Hệ trục tọa độ",
        "Cube" => "Hình lập phương",
        "Right triangle" => "Tam giác vuông",
        "Diamond" => "Hình thoi",
        "Parallelogram" => "Hình bình hành",
        "Trapezoid" => "Hình thang",
        "Pentagon" => "Ngũ giác",
        "Hexagon" => "Lục giác",
        "Star" => "Ngôi sao",
        "Narrow lines" => "Giấy kẻ hẹp",
        "School squares" => "Giấy ô ly",
        "Small squares" => "Giấy ô nhỏ",
        "Triangle grid" => "Lưới tam giác",
        "Cornell notes" => "Giấy Cornell",
        "Dark squares" => "Bảng đen kẻ ô",
        "Solid line" => "Nét liền",
        "Colors" => "Màu",
        "Find a note / Open the first one" => "Tìm ghi chú / Mở ghi chú đầu tiên",
        "Dashed line" => "Nét đứt",
        "Free lasso" => "Khoanh tự do",
        "Square lasso" => "Khoanh vuông",
        "Keys and buttons" => "Phím tắt và nút",
        "Change keys…" => "Đổi phím…",
        "Letters for tools" => "Phím chữ cho công cụ",
        "Click a letter, then press another one. If a tool already has it, the two swap." => {
            "Bấm vào một chữ rồi nhấn phím mới. Nếu công cụ khác đang dùng phím đó, hai bên đổi cho nhau."
        }
        "Press a letter…" => "Nhấn một chữ…",
        "Use the original letters" => "Dùng lại phím ban đầu",
        "While holding a mouse button" => "Khi giữ nút chuột",
        "Double-click on the page" => "Nhấp đúp vào trang",
        "Many pens do this with a button. The tool stays until you double-click again. Hold the second click to have it only until you let go." => {
            "Nhiều bút làm việc này bằng nút trên thân. Công cụ được giữ tới khi bạn nhấp đúp lần nữa. Giữ lần nhấp thứ hai thì chỉ dùng tới khi bạn thả ra."
        }
        "Double-click" => "Nhấp đúp",
        "Right button" => "Chuột phải",
        "Middle button (wheel)" => "Chuột giữa (con lăn)",
        "Scrolling with a touchpad" => "Cuộn bằng bàn di chuột",
        "With Direct, the page follows your fingers. If it causes trouble, choose Compatible." => "Với Trực tiếp, trang đi theo ngón tay. Nếu gặp lỗi, hãy chọn Tương thích.",
        "Direct" => "Trực tiếp",
        "Compatible" => "Tương thích",
        "Hold key to use temporarily" => "Chỉ dùng khi đang giữ phím",
        "Holding {key} also uses this eraser" => "Giữ phím {key} cũng dùng kiểu tẩy này",
        "Holding {key} also uses this selection" => "Giữ phím {key} cũng dùng kiểu chọn này",
        "New folder" => "Thư mục mới",
        "New folder…" => "Thư mục mới…",
        "Folder name" => "Tên thư mục",
        "Create" => "Tạo",
        "Move to folder" => "Chuyển vào thư mục",
        "Remove from folder" => "Đưa ra khỏi thư mục",
        "Delete folder (keep notes)" => "Xóa thư mục (giữ lại ghi chú)",
        "Open tabs" => "Đang mở",
        "Settings" => "Cài đặt",
        "Settings…" => "Cài đặt…",
        "General" => "Chung",
        "Screen" => "Màn hình",
        "Pen and writing" => "Bút và nét viết",
        "Backup and cloud" => "Sao lưu và đám mây",
        "About FreeInk" => "Phiên bản FreeInk",
        "Layout" => "Kiểu giao diện",
        "Compact puts the tools beside the note title. Simple has one small row, and all the rest is your page." => {
            "Gọn: công cụ nằm cạnh tên ghi chú. Đơn giản: chỉ một hàng nhỏ, còn lại là trang giấy."
        }
        "Full" => "Đầy đủ",
        "Compact" => "Gọn",
        "Simple" => "Đơn giản",
        "Click again for colors, width, and more" => "Bấm lần nữa để chọn màu, độ dày và kiểu",
        "Zoom" => "Thu phóng",
        "Full screen" => "Toàn màn hình",
        "Leave full screen" => "Thoát toàn màn hình",
        "Hide menus and focus on your page ({keys})" => {
            "Ẩn thanh tiêu đề, chỉ giữ trang giấy và công cụ ({keys})"
        }
        "Keep your notes up to date across all your computers" => {
            "Dùng chung ghi chú trên mọi máy tính của bạn"
        }
        "Daily backup of all notes, optionally to a USB drive or cloud folder" => {
            "Tự động sao lưu mỗi ngày, có thể lưu thêm vào USB hoặc thư mục đám mây"
        }
        "Open…" => "Mở…",
        "Keep pens and colors within reach. Drag anywhere on screen." => {
            "Đặt bút và màu ngay cạnh tay, kéo đến đâu tùy thích."
        }
        "Show performance stats to include when reporting lag" => {
            "Hiện thông số vẽ để gửi kèm khi báo lỗi chậm"
        }
        "Hide toolbar" => "Ẩn thanh công cụ",
        "Show toolbar" => "Hiện thanh công cụ",
        "Close tab" => "Đóng thẻ",
        "Close other tabs" => "Đóng các thẻ khác",
        "Close all tabs" => "Đóng tất cả thẻ",
        "Close tab / Close all tabs" => "Đóng thẻ / Đóng tất cả",
        "Close FreeInk when no tab is open" => "Đóng FreeInk khi không còn thẻ nào",
        "Next tab / Previous tab" => "Thẻ sau / Thẻ trước",
        "What are you writing today?" => "Hôm nay bạn muốn viết gì?",
        "Open a file…" => "Mở tệp…",
        "PDF, Word, pictures and .freeink" => "PDF, Word, ảnh và .freeink",
        "Name" => "Tên",
        "Sort by" => "Sắp xếp theo",
        "My own order" => "Thứ tự tự xếp",
        "Last changed" => "Ngày sửa",
        "Last opened" => "Vừa mở",
        "Date created" => "Ngày tạo",
        "Number of pages" => "Số trang",
        "Reverse the order" => "Đảo thứ tự",
        "Show as cards" => "Dạng lưới",
        "Show as a list" => "Dạng danh sách",
        "Size: smaller shows more notes at once" => "Cỡ: nhỏ hơn thì hiện nhiều ghi chú hơn",
        "Search notes…" => "Tìm ghi chú…",
        "No matching notes" => "Không tìm thấy ghi chú phù hợp",
        "Saved on this device" => "Lưu trên máy này",
        "Untitled note" => "Ghi chú chưa đặt tên",
        "Unsaved" => "Chưa lưu",
        "Delete this note permanently?" => "Xóa vĩnh viễn ghi chú này?",
        "page" | "pages" => "trang",
        "Page" => "Trang",
        "Show all pages" => "Xem tất cả các trang",
        "Done" => "Xong",
        "chosen" => "đã chọn",
        "Choose this page" => "Chọn trang này",
        "Add a page here" => "Thêm trang vào đây",
        "Click a page to open it." => "Bấm vào một trang để mở.",
        "Click a page to open it, drag to reorder, or click the circle to select." => {
            "Bấm vào trang để mở, kéo để đổi vị trí, hoặc bấm vòng tròn để chọn."
        }
        "Previous page" => "Trang trước",
        "Next page" => "Trang sau",
        "Zoom in" => "Phóng to",
        "Zoom out" => "Thu nhỏ",
        "Eraser" => "Tẩy",
        "Saved" => "Đã lưu",
        "Saving…" => "Đang lưu…",
        "Save failed" => "Lưu thất bại",
        "Save" => "Lưu",
        "Save now" => "Lưu ngay",
        "Save to .freeink file…" => "Lưu thành tệp .freeink…",
        "Save a copy as…" => "Lưu bản sao mới…",
        "Show in folder" => "Mở thư mục chứa tệp",
        "Open" => "Mở tệp",
        "Stop saving to this file" => "Ngừng lưu vào tệp này",
        "Open .freeink file…" => "Mở tệp .freeink…",
        "Back up all notes…" => "Sao lưu tất cả ghi chú…",
        "Automatic backup…" => "Sao lưu tự động…",
        "Automatic backup" => "Sao lưu tự động",
        "FreeInk copies all notes once a day and keeps up to three copies. If your notes are damaged, it opens the newest good copy." => {
            "FreeInk tự sao lưu toàn bộ ghi chú mỗi ngày một lần và giữ tối đa 3 bản. Nếu ghi chú gặp sự cố, FreeInk sẽ mở bản sao tốt mới nhất."
        }
        "On this computer" => "Trên máy tính này",
        "In a second folder" => "Thư mục dự phòng",
        "Newest copy: {day}" => "Bản mới nhất: {day}",
        "No copy yet" => "Chưa có bản sao nào",
        "Choose a USB drive or a cloud folder, so that your notes survive a broken disk." => {
            "Chọn ổ USB hoặc thư mục đám mây để ghi chú vẫn an toàn khi ổ cứng hỏng."
        }
        "Choose folder…" => "Chọn thư mục…",
        "Change folder…" => "Đổi thư mục…",
        "Stop using it" => "Ngừng dùng",
        "Could not use this folder" => "Không dùng được thư mục này",
        "The automatic backup failed" => "Sao lưu tự động thất bại",
        "The backup to the second folder failed" => "Không sao lưu được vào thư mục dự phòng",
        "The folder cannot be reached" => "Không truy cập được thư mục",
        "Unsupported folder name" => "Tên thư mục không được hỗ trợ",
        "Your notes were damaged, so FreeInk opened its backup of {day}. The damaged file was kept." => {
            "Kho ghi chú bị lỗi nên FreeInk đã mở bản sao lưu ngày {day}. Tệp cũ vẫn được giữ lại."
        }
        "The file with your notes was lost, so FreeInk opened its backup of {day}." => {
            "Không tìm thấy tệp kho ghi chú nên FreeInk đã mở bản sao lưu ngày {day}."
        }
        "The file with your notes was lost, and no backup with notes could be opened." => {
            "Không tìm thấy tệp kho ghi chú và cũng không mở được bản sao lưu nào."
        }
        "A good copy may still be in {folder}: connect that drive, choose Import, and open the newest one. New backups will no longer be saved there." => {
            "Có thể vẫn còn bản tốt trong {folder}: hãy cắm ổ đĩa đó, chọn Nhập tệp rồi mở bản mới nhất. Bản sao lưu mới sẽ không còn được lưu vào đó nữa."
        }
        "Import" => "Nhập tệp",
        "Export" => "Xuất tệp",
        "Export note" => "Xuất ghi chú",
        "Export PDF" => "Xuất PDF",
        "Export PNG" => "Xuất PNG",
        "Export JPG" => "Xuất JPG",
        "Save .freeink" => "Lưu .freeink",
        "Save backup" => "Lưu bản sao lưu",
        "Copy image" => "Sao chép ảnh",
        "Cancel" => "Hủy",
        "Close" => "Đóng",
        "Create note" => "Tạo ghi chú",
        "Rename" => "Đổi tên",
        "Damaged" => "Hỏng",
        "Delete" => "Xóa",
        "Duplicate" => "Tạo bản sao",
        "Add page" => "Thêm trang",
        "Delete page" => "Xóa trang",
        "Clear page" => "Xóa nội dung trang",
        "Duplicate page" => "Tạo bản sao trang",
        "Pen" => "Bút mực",
        "Fountain pen" => "Bút máy",
        "Pencil" => "Bút chì",
        "Highlighter" => "Bút đánh dấu",
        "Stroke eraser" => "Tẩy cả nét",
        "Partial eraser" => "Tẩy từng phần",
        "Lasso" => "Khoanh chọn",
        "Shapes" => "Hình dạng",
        "Text" => "Văn bản",
        "Pan" => "Di chuyển",
        "Ruler" => "Thước",
        "Ruler: draw straight lines" => "Thước: vẽ đường thẳng",
        "Paper" => "Giấy",
        "Width" => "Độ dày",
        "Size" => "Cỡ chữ",
        "Ink smoothing" => "Làm mượt nét",
        "Natural" => "Tự nhiên",
        "To front" => "Đưa lên trên cùng",
        "To back" => "Đưa xuống dưới cùng",
        "Image inserted" => "Đã chèn ảnh",
        "There is nothing to paste" => "Không có gì để dán",
        "Drop files to open or insert them" => "Thả tệp vào đây để mở hoặc chèn",
        "Pen pressure" => "Lực nhấn bút",
        "Cursor on page" => "Con trỏ trên trang",
        "Match tool" => "Theo công cụ",
        "Dot" => "Chấm",
        "Cross" => "Chữ thập",
        "When off, every stroke has the same width" => {
            "Khi tắt, mọi nét viết sẽ có độ dày như nhau"
        }
        "Smooth" => "Rất mượt",
        "Off" => "Tắt",
        "Ruled paper" => "Giấy kẻ ngang",
        "Blank paper" => "Giấy trắng",
        "Graph paper" => "Giấy ô vuông",
        "Dot grid" => "Giấy chấm",
        "Blackboard" => "Bảng đen",
        "Music staff" => "Khuông nhạc",
        "File name" => "Tên tệp",
        "Pages to export" => "Trang cần xuất",
        "Notes" => "Ghi chú",
        "Pages" => "Trang",
        "Portrait" => "Dọc",
        "Landscape" => "Ngang",
        "PDF pages keep their original background" => {
            "Trang này từ tệp PDF nên không đổi được mẫu giấy"
        }
        "Some content near the bottom wouldn't fit on landscape paper" => {
            "Phần dưới trang có nội dung sẽ bị tràn nếu đổi sang giấy ngang"
        }
        "All pages" => "Tất cả trang",
        "Current page" => "Trang hiện tại",
        "Custom range" => "Chọn trang",
        "Include paper lines & background" => "Kèm mẫu giấy và màu nền",
        "Format" => "Định dạng",
        "Resolution" => "Độ phân giải",
        "Background" => "Nền trang",
        "Paper style" => "Theo mẫu giấy",
        "White" => "Trắng",
        "Transparent" => "Trong suốt",
        "Current note (.freeink)" => "Ghi chú hiện tại (.freeink)",
        "All notes backup" => "Sao lưu tất cả ghi chú",
        "Pen / Fountain pen / Pencil / Highlighter" => "Bút mực / Bút máy / Bút chì / Bút đánh dấu",
        "Stroke eraser / Partial eraser" => "Tẩy cả nét / Tẩy từng phần",
        "Lasso / Shapes / Text / Pan" => "Khoanh chọn / Hình dạng / Văn bản / Di chuyển",
        "Pan canvas" => "Kéo trang",
        "Save as .freeink" => "Lưu thành tệp .freeink",
        "Open .freeink, PDF, Word, or image" => "Mở tệp .freeink, PDF, Word hoặc ảnh",
        "PDF opened, the original file stays as it is" => {
            "Đã mở tệp PDF (tệp gốc vẫn được giữ nguyên)"
        }
        "Protected PDF" => "PDF có mật khẩu",
        "\"{file}\" opens only with its password." => "Cần nhập mật khẩu để mở \"{file}\".",
        "Password" => "Mật khẩu",
        "This password is wrong." => "Mật khẩu chưa đúng.",
        "The note keeps a copy of the PDF without the password." => {
            "Ghi chú sẽ lưu một bản sao PDF không đặt mật khẩu."
        }
        "This PDF is protected with a password" => "Tệp PDF này được bảo vệ bằng mật khẩu",
        "This PDF is damaged or not supported" => "Tệp PDF này bị hỏng hoặc không được hỗ trợ",
        "This PDF is damaged. Print it to a new PDF and open that one." => {
            "Tệp PDF này bị hỏng. Hãy in nó ra một tệp PDF mới rồi mở tệp đó."
        }
        "This PDF has no pages" => "Tệp PDF này không có trang nào",
        "Export dialog" => "Xuất ghi chú",
        "Print" => "In",
        "Print…" => "In…",
        "Printing…" => "Đang in…",
        "Sent to the printer" => "Đã gửi tới máy in",
        "Could not print: {error}" => "Không in được: {error}",
        "The print job stopped" => "Lệnh in đã bị dừng giữa chừng",
        "Font" => "Phông chữ",
        "Usual font" => "Phông mặc định",
        "Search fonts…" => "Tìm phông chữ…",
        "Without Vietnamese letters" => "Thiếu dấu tiếng Việt",
        "Snap to text" => "Bám theo chữ",
        "Freely" => "Tự do",
        "Highlighter: snap to text" => "Bút đánh dấu: bám theo chữ",
        "Printer" => "Máy in",
        "Looking for printers…" => "Đang tìm máy in…",
        "Printer settings…" => "Tùy chọn máy in…",
        "System print dialog…" => "Hộp thoại in của hệ thống…",
        "This printer asks for a password. Use the print window of the system" => {
            "Máy in này yêu cầu mật khẩu. Hãy dùng hộp thoại in của hệ thống"
        }
        "Pages to print" => "Trang cần in",
        "All" => "Tất cả",
        "This page" => "Trang này",
        "Choose" => "Tự chọn",
        "Copies" => "Số bản",
        "More copies" => "Tăng số bản",
        "Fewer copies" => "Giảm số bản",
        "Paper size" => "Khổ giấy",
        "Margins" => "Lề",
        "None" => "Không",
        "Normal" => "Bình thường",
        "Margin width" => "Độ rộng lề",
        "Narrower margins" => "Lề hẹp hơn",
        "Wider margins" => "Lề rộng hơn",
        "Page scale" => "Tỉ lệ trang",
        "Smaller pages" => "Trang nhỏ hơn",
        "Larger pages" => "Trang lớn hơn",
        "Printers leave a thin edge of the paper empty. What lies there is not printed: look at the preview." => {
            "Máy in luôn chừa trống một mép giấy mỏng. Nội dung nằm sát mép này sẽ không được in — hãy kiểm tra ở khung xem trước."
        }
        "Color" => "Màu sắc",
        "In color" => "In màu",
        "Black and white" => "Đen trắng",
        "Print on both sides" => "In hai mặt",
        "No" => "Không",
        "Like a book" => "Lật như sách",
        "Like a calendar" => "Lật như lịch",
        "This printer prints one side at a time. FreeInk prints the front sides, then shows how to put the sheets back for the others." => {
            "Máy in này mỗi lần chỉ in một mặt. FreeInk sẽ in hết các mặt trước, rồi hướng dẫn bạn đặt giấy lại để in mặt sau."
        }
        "Turn the sheets over" => "Lật giấy để in mặt sau",
        "1. Wait until all sheets have come out." => "1. Chờ máy in xong hết giấy.",
        "2. Put the stack back so that the empty sides get printed. The edge that came out first goes in first again." => {
            "2. Đặt cả xấp giấy vào lại khay để in mặt trống. Cạnh nào ra trước thì đưa vào trước."
        }
        "3. Look at the sheet on top of the stack. Which page is printed on it?" => {
            "3. Xem tờ nằm trên cùng của xấp giấy. Mặt đã in là trang nào?"
        }
        "First page: page {page}" => "Trang đầu: trang {page}",
        "Last page: page {page}" => "Trang cuối: trang {page}",
        "Not sure how your printer takes the paper? Try it with two sheets first." => {
            "Chưa chắc máy in lấy giấy chiều nào? Hãy thử trước với hai tờ."
        }
        "Print the back sides" => "In mặt sau",
        "Sheets of paper: {count}" => "Số tờ giấy: {count}",
        "No printer is set up" => "Chưa có máy in nào được cài đặt",
        "Undo / Redo" => "Hoàn tác / Làm lại",
        "Delete selection" => "Xóa phần đã chọn",
        "Image (PNG/JPG)" => "Ảnh (PNG/JPG)",
        "Keyboard shortcuts" => "Phím tắt",
        "Help" => "Trợ giúp",
        "Quick tour" => "Xem hướng dẫn nhanh",
        "Walk through each button and see what it does." => {
            "FreeInk sẽ chỉ từng nút và giải thích công dụng."
        }
        "User guide" => "Hướng dẫn sử dụng",
        "Step-by-step guides for writing, printing, and more (opens in browser)." => {
            "Cách viết, in, chừa chỗ giải bài từng bước (mở trong trình duyệt)."
        }
        "Troubleshooting" => "Xử lý sự cố",
        "Fixes for pen, printer, or missing-note issues (opens in browser)." => {
            "Cách khắc phục lỗi bút, máy in hoặc mất ghi chú (mở trong trình duyệt)."
        }
        "Contact the developer" => "Liên hệ nhà phát triển",
        "Ask a question, report a bug, or share feedback." => {
            "Hỏi cách dùng, báo lỗi hoặc gửi góp ý."
        }
        "Work faster with your keyboard." => "Thao tác nhanh hơn bằng bàn phím.",
        "Open {page} in your browser" => "Hãy mở {page} trong trình duyệt",
        "Need help?" => "Cần trợ giúp?",
        "Find step-by-step guides, troubleshooting tips, and a way to contact the developer. You can also replay this tour anytime." => {
            "Xem hướng dẫn từng bước, cách xử lý sự cố và gửi góp ý cho nhà phát triển. Bạn cũng có thể xem lại phần giới thiệu này bất cứ lúc nào."
        }
        "Welcome to FreeInk" => "Chào mừng đến với FreeInk",
        "Your ideas, in your own handwriting." => "Ý tưởng của bạn, bằng nét chữ của bạn.",
        "Try writing here with your pen — FreeInk saves automatically.\nClick “+ New note” on the left for a fresh page.\nNeed help? Click “Help” at the bottom left." => {
            "Hãy thử viết vào đây bằng bút — FreeInk sẽ tự động lưu.\nBấm “+ Ghi chú mới” ở bên trái để tạo trang mới.\nCần trợ giúp? Bấm “Trợ giúp” ở góc dưới bên trái."
        }
        "Tools" => "Công cụ",
        "Edit" => "Chỉnh sửa",
        "Text tool" => "Công cụ Văn bản",
        "Files" => "Tệp",
        "Deselect" => "Bỏ chọn",
        "Leave room in a PDF / Take it back" => "Chừa chỗ trống trong PDF / Thu gọn lại",
        "Bold / Italic / Underline (Word)" => "Đậm / Nghiêng / Gạch chân (Word)",
        "Skip" => "Bỏ qua",
        "Next" => "Tiếp",
        "Back" => "Quay lại",
        "Start writing" => "Bắt đầu viết",
        "Write on the page" => "Viết lên trang",
        "Write with your pen: press harder for a wider line. Use two fingers or Ctrl + scroll wheel to move and zoom. Hold Space to drag the page." => {
            "Dùng bút để viết: nhấn mạnh hơn để nét dày hơn. Dùng hai ngón tay hoặc giữ Ctrl và lăn chuột để di chuyển, phóng to. Giữ Space để kéo trang."
        }
        "Pen, pencil, and highlighter" => "Bút mực, bút chì và bút đánh dấu",
        "Each tool remembers its own color and width. The highlighter snaps to text underneath, or click it again to highlight freely. Shortcuts: P, K, and H." => {
            "Mỗi bút nhớ màu và độ dày riêng. Bút đánh dấu tự bám theo chữ, hoặc bấm thêm lần nữa để tô tự do. Phím tắt: P, K và H."
        }
        "Color and width" => "Màu và độ dày",
        "Click + to pick any color. Keys 1–8 switch colors, and [ or ] make your stroke thinner or thicker." => {
            "Bấm + để chọn màu tùy ý. Phím 1–8 đổi màu, phím [ và ] làm nét mảnh hơn hoặc dày hơn."
        }
        "Two erasers" => "Hai kiểu tẩy",
        "Click once for the eraser, or click again to switch modes: Stroke eraser removes whole lines, while Partial eraser removes only what it touches. Your pen's eraser end works too." => {
            "Bấm một lần để chọn tẩy, bấm thêm lần nữa để đổi kiểu: Tẩy cả nét xóa nguyên đường vẽ, còn Tẩy từng phần chỉ xóa chỗ chạm vào. Đầu tẩy của bút cũng dùng được."
        }
        "Move what you wrote" => "Di chuyển phần đã viết",
        "Draw a loop around ink, text, or images to move, resize, copy, or delete them." => {
            "Khoanh một vòng quanh nét viết, chữ hoặc ảnh để di chuyển, đổi kích thước, sao chép hoặc xóa."
        }
        "Shapes and straight lines" => "Hình dạng và đường thẳng",
        "Click Shapes, then click again to browse 15 ready-made shapes. Use the ruler at the end of the row to draw straight lines — drag to move it, or grab its ends to rotate." => {
            "Bấm Hình dạng, rồi bấm thêm lần nữa để chọn 15 hình có sẵn. Thước ở cuối hàng giúp vẽ đường thẳng: kéo để di chuyển, nắm hai đầu để xoay."
        }
        "Make room to solve homework" => "Chừa chỗ để giải bài",
        "With this tool, click a line in a PDF or Word file and press Enter: the text below shifts down, leaving space to write by hand. On other pages, it types text." => {
            "Chọn công cụ này, bấm vào một dòng trong tệp PDF hoặc Word rồi nhấn Enter: chữ bên dưới sẽ dời xuống để bạn viết tay. Ở trang khác, công cụ này dùng để gõ chữ."
        }
        "Open your files" => "Mở tệp của bạn",
        "Open PDFs, Word files, images, and .freeink notes — or just drag and drop them into the window. PDFs stay as sharp as the original." => {
            "Mở tệp PDF, Word, ảnh và ghi chú .freeink — hoặc kéo thả thẳng vào cửa sổ. Tệp PDF luôn giữ nguyên độ nét như bản gốc."
        }
        "Save, print, and share" => "Lưu, in và chia sẻ",
        "Your notes save automatically. Under Save you can print, keep a standalone file, and set up daily backups. Export creates a crisp PDF or image." => {
            "Ghi chú được tự động lưu. Trong mục Lưu, bạn có thể in, lưu thành tệp riêng hoặc bật sao lưu mỗi ngày. Mục Xuất tệp giúp tạo PDF sắc nét hoặc ảnh."
        }
        "Pages and paper" => "Trang và mẫu giấy",
        "Use the buttons in the corner to switch paper styles, portrait or landscape, add pages, and zoom. Click the page number to reorder, copy, or delete pages." => {
            "Dùng các nút ở góc trang để đổi mẫu giấy, xoay dọc/ngang, thêm trang và phóng to thu nhỏ. Bấm vào số trang để sắp xếp, tạo bản sao hoặc xóa trang."
        }
        "All your notes" => "Tất cả ghi chú",
        "Create new notes, search, and browse your list here. Click Pages to see thumbnails of the open note. The top button hides or shows this sidebar." => {
            "Tạo ghi chú mới, tìm kiếm và xem danh sách tại đây. Bấm Trang để xem hình nhỏ các trang đang mở. Nút ở trên cùng dùng để ẩn hoặc hiện thanh bên."
        }
        "Show advanced info" => "Hiện thông tin nâng cao",
        "Hardware acceleration" => "Tăng tốc phần cứng",
        "The graphics card draws the window. Turn this off if FreeInk flickers or looks wrong. Restart FreeInk to apply." => "Card đồ họa vẽ cửa sổ. Tắt nếu FreeInk bị nháy hoặc hiện sai. Mở lại FreeInk để áp dụng.",
        "Quick tools button" => "Nút công cụ nhanh",
        "Quick tools" => "Công cụ nhanh",
        "Hide quick tools" => "Ẩn công cụ nhanh",
        "Drag to move" => "Kéo để di chuyển",
        "Thinner" => "Mảnh hơn",
        "Thicker" => "Dày hơn",
        "Custom color" => "Màu tùy chỉnh",
        "Hex color" => "Mã màu hex",
        "Hue" => "Sắc màu",
        "Saturation" => "Độ bão hòa",
        "Brightness" => "Độ sáng",
        "Page copied" => "Đã sao chép ảnh trang",
        "Pin to top" => "Ghim lên đầu",
        "Unpin" => "Bỏ ghim",
        "Trash" => "Thùng rác",
        "Move to trash" => "Chuyển vào thùng rác",
        "Note moved to trash" => "Đã chuyển ghi chú vào thùng rác",
        "{n} notes moved to trash" => "Đã chuyển {n} ghi chú vào thùng rác",
        "Delete folder and its notes" => "Xóa thư mục và ghi chú bên trong",
        "Deleted notes stay here for 30 days. Each computer has its own trash." => {
            "Ghi chú đã xóa được giữ ở đây 30 ngày. Mỗi máy có thùng rác riêng."
        }
        "The trash is empty." => "Thùng rác trống.",
        "Empty trash" => "Dọn sạch thùng rác",
        "Delete all notes in the trash permanently?" => {
            "Xóa vĩnh viễn mọi ghi chú trong thùng rác?"
        }
        "This note is damaged and cannot be restored." => {
            "Ghi chú này bị hỏng và không khôi phục được."
        }
        "New note created" => "Đã tạo ghi chú mới",
        "Note duplicated" => "Đã tạo bản sao ghi chú",
        "Editable note imported" => "Đã nhập ghi chú có thể chỉnh sửa",
        "That file will not change any more. The note stays in FreeInk" => {
            "Tệp đó sẽ không còn thay đổi nữa. Ghi chú vẫn được giữ trong FreeInk"
        }
        "Undo" => "Hoàn tác",
        "Redo" => "Làm lại",
        "Fit" => "Vừa trang",
        "Options" => "Tùy chọn",
        "Theme" => "Giao diện",
        "System" => "Theo hệ thống",
        "Light" => "Sáng",
        "Dark" => "Tối",
        "Light mode" => "Chế độ sáng",
        "Dark mode" => "Chế độ tối",
        "Language" => "Ngôn ngữ",
        "Line" => "Đường thẳng",
        "Arrow" => "Mũi tên",
        "Rectangle" => "Hình chữ nhật",
        "Ellipse" => "Hình elip",
        "Triangle" => "Hình tam giác",
        "Type your note…" => "Nhập nội dung…",
        "Press Enter for blank lines here, Delete to remove them" => {
            "Nhấn Enter để chừa thêm dòng trống, nhấn Delete để bớt lại"
        }
        "Keeps every stroke, shape, text box, image, and eraser mask fully editable." => {
            "Giữ nguyên mọi nét viết, hình vẽ, chữ, ảnh và vùng tẩy để mở chỉnh sửa lại sau."
        }
        "If reporting a bug, tell us what you did and what happened. For pen issues, please mention your tablet model." => {
            "Nếu báo lỗi, hãy mô tả bạn đã làm gì và điều gì xảy ra. Với lỗi bút, vui lòng ghi thêm tên bảng vẽ."
        }
        "Your email (to receive the invitation)" => "Email của bạn (để nhận lời mời)",
        "Your email (optional, if you'd like a reply)" => {
            "Email của bạn (không bắt buộc, nếu muốn nhận phản hồi)"
        }
        "Include recent crash logs" => "Gửi kèm nhật ký lỗi gần đây",
        "May contain file names or snippets of text from your notes" => {
            "Có thể chứa tên tệp hoặc một vài chữ trong ghi chú"
        }
        "Show" => "Xem",
        "Also included: {computer}. Your notes are not included." => {
            "Sẽ gửi kèm: {computer}. Ghi chú của bạn không được gửi kèm."
        }
        "Send" => "Gửi",
        "Report sent. Thank you!" => "Đã gửi. Cảm ơn bạn!",
        "Check the email address." => "Vui lòng kiểm tra lại địa chỉ email.",
        "Too many reports sent. Please wait a minute and try again." => {
            "Bạn vừa gửi quá nhiều lần. Vui lòng chờ một phút rồi thử lại."
        }
        "Could not send your report. Check your internet connection and try again." => {
            "Chưa gửi được. Vui lòng kiểm tra kết nối mạng rồi thử lại."
        }
        "Could not send your report." => "Chưa gửi được.",
        "Checking…" => "Đang kiểm tra…",
        "Downloading…" => "Đang tải…",
        "Installing…" => "Đang cài đặt…",
        "Click to try again" => "Bấm để thử lại",
        "Check for updates" => "Kiểm tra cập nhật",
        "There is a new FreeInk in the Microsoft Store." => {
            "Đã có phiên bản FreeInk mới trên Microsoft Store."
        }
        "Open the Store to update" => "Mở Store để cập nhật",
        "Restart to update" => "Khởi động lại để cập nhật",
        "You have the latest FreeInk version." => "Bạn đang dùng phiên bản FreeInk mới nhất.",
        "Update ready to install" => "Bản cập nhật đã sẵn sàng cài đặt",
        "Could not open your saved notes. Changes are not being saved; use Save to .freeink file to keep them." => {
            "Không thể mở kho ghi chú đã lưu. Các thay đổi đang không được lưu; hãy dùng Lưu thành tệp .freeink để giữ lại."
        }
        "FreeInk closed unexpectedly while opening \"{title}\", so another note was opened instead." => {
            "FreeInk gặp lỗi và tự đóng khi mở \"{title}\", nên đã chuyển sang mở một ghi chú khác."
        }
        "{count} damaged notes could not be opened. They were left untouched in the database." => {
            "Không mở được {count} ghi chú bị hỏng. Chúng vẫn được giữ nguyên trên máy."
        }
        "This note is damaged. It stays untouched in the library." => {
            "Ghi chú này bị hỏng và vẫn được giữ nguyên trong kho ghi chú."
        }
        "The library is damaged" => "Kho ghi chú bị hỏng",
        "The library is damaged. Restart FreeInk to go back to its last good copy." => {
            "Kho ghi chú bị hỏng. Hãy khởi động lại FreeInk để khôi phục bản sao tốt gần nhất."
        }
        "{count} damaged notes were left out" => "đã bỏ qua {count} ghi chú bị hỏng",
        "Could not save notes before updating" => "Không thể lưu ghi chú trước khi cập nhật",
        "Saved to {file}" => "Đã lưu vào {file}",
        "Saved to {file}. The other version that was in it is now the note \"{title}\"" => {
            "Đã lưu vào {file}. Phiên bản cũ có sẵn trong tệp được lưu thành ghi chú \"{title}\""
        }
        "other version" => "bản khác",
        "{file} was changed elsewhere, so this is its content now. Undo brings back your pages" => {
            "{file} đã được sửa ở nơi khác nên nội dung mới đã được tải lại. Hoàn tác để lấy lại các trang của bạn"
        }
        "The file holds something that FreeInk cannot read, so it was not replaced. Use {mod}+Shift+S to save to another file" => {
            "FreeInk không đọc được nội dung trong tệp nên không ghi đè. Hãy dùng {mod}+Shift+S để lưu thành tệp khác"
        }
        "Saved \"{file}\"" => "Đã lưu \"{file}\"",
        "Saved in FreeInk · {mod}+Shift+S to save as .freeink" => {
            "Đã lưu trong FreeInk · {mod}+Shift+S để lưu thành tệp .freeink"
        }
        "Backed up {count} notes" => "Đã sao lưu {count} ghi chú",
        "Backup failed" => "Sao lưu thất bại",
        "Restored {count} notes from backup" => "Đã khôi phục {count} ghi chú từ bản sao lưu",
        "Switched to open note \"{title}\"" => "Đã chuyển sang ghi chú đang mở \"{title}\"",
        "You can only write with ink on this Word file" => "Tệp Word này chỉ hỗ trợ viết tay",
        "If the file is open in Word, close it there first" => {
            "Nếu tệp đang mở trong Word, hãy đóng nó ở đó trước"
        }
        "Save as a Word file, then export from Word" => {
            "Hãy lưu thành tệp Word rồi xuất trong Microsoft Word"
        }
        "Word file opened. Your changes are saved to it automatically" => {
            "Đã mở tệp Word. Thay đổi của bạn được tự lưu vào tệp này"
        }
        "{file} is protected, or was changed or moved elsewhere, so it is not saved automatically. {mod}+S saves your version" => {
            "{file} bị khóa ghi, hoặc đã được sửa hay chuyển đi nơi khác, nên không tự lưu được. Nhấn {mod}+S để lưu bản của bạn"
        }
        "{file} was changed elsewhere, so this is its content now" => {
            "{file} đã được sửa ở nơi khác nên nội dung mới đã được tải lại"
        }
        "Click in the text to type" => "Bấm vào chữ để gõ",
        "Save as another Word file…" => "Lưu thành tệp Word khác…",
        "Bold" => "Đậm",
        "Italic" => "Nghiêng",
        "Underline" => "Gạch chân",
        "Align left" => "Căn trái",
        "Center" => "Căn giữa",
        "Align right" => "Căn phải",
        "Justify" => "Căn đều hai bên",
        "The Word file is damaged" => "Tệp Word bị hỏng",
        "This change cannot be saved in the Word file" => "Không lưu được thay đổi này vào tệp Word",
        "This part of the document cannot be edited here" => {
            "Phần này của tài liệu không chỉnh sửa được ở đây"
        }
        "Could not process the Word file" => "Không xử lý được tệp Word",
        "the editor stopped unexpectedly" => "trình xử lý dừng đột ngột",
        "There is no text here that ink could belong to" => {
            "Ở đây không có chữ nào để gắn nét viết vào"
        }
        "protected text was edited" => "phần chữ được bảo vệ đã bị sửa",
        "a table was moved or deleted" => "một bảng đã bị di chuyển hoặc xóa",
        "the tables in the saved file don't match" => "cấu trúc bảng sau khi lưu không khớp",
        "the saved file does not match the original" => "tệp sau khi lưu không khớp với bản gốc",
        "an embedded item was copied" => "một mục nhúng đã bị sao chép",
        "a link was copied" => "một liên kết đã bị sao chép",
        "this is not a standard Word file" => "đây không phải tệp Word tiêu chuẩn",
        "a table is right before this spot" => "có một bảng ngay trước vị trí này",
        "Word file opened" => "Đã mở tệp Word",
        "Word file opened without {count} images FreeInk could not read" => {
            "Đã mở tệp Word (bỏ qua {count} ảnh không hỗ trợ)"
        }
        "Supported: .freeink, .pdf, .docx, PNG, JPG, WebP, GIF" => {
            "Hỗ trợ: .freeink, .pdf, .docx, PNG, JPG, WebP, GIF"
        }
        "Exported \"{file}\"" => "Đã xuất \"{file}\"",
        "Exported {count} images" => "Đã xuất {count} ảnh",
        "Could not draw the page" => "Không thể vẽ trang này",
        "Could not copy" => "Không thể sao chép",
        "The graphics card failed twice, so FreeInk now draws without it. You can turn it on again in Settings > Screen." => {
            "Card đồ họa bị lỗi hai lần nên FreeInk tạm vẽ không cần card. Bạn có thể bật lại trong Cài đặt > Màn hình."
        }
        "FreeInk {version} did not start here. Your previous version is back." => {
            "FreeInk {version} không khởi động được trên máy này. Đã quay lại phiên bản trước đó."
        }
        "FreeInk {version} is available" => "Đã có FreeInk {version}",
        "copy" => "bản sao",
        "FreeInk Notebook" => "Ghi chú FreeInk",
        "FreeInk Backup" => "Bản sao lưu FreeInk",
        "FreeInk, PDF, Word, or image" => "FreeInk, PDF, Word hoặc ảnh",
        "PDF Document" => "Tài liệu PDF",
        "JPEG Image" => "Ảnh JPEG",
        "PNG Image" => "Ảnh PNG",
        "Black" => "Đen",
        "Red" => "Đỏ",
        "Orange" => "Cam",
        "Green" => "Xanh lá",
        "Blue" => "Xanh dương",
        "Purple" => "Tím",
        "Pink" => "Hồng",
        "Thinner / Thicker" => "Mảnh hơn / Dày hơn",
        "Zoom in / Zoom out / 100%" => "Phóng to / Thu nhỏ / 100%",
        "Previous page / Next page" => "Trang trước / Trang sau",
        "First page / Last page" => "Trang đầu / Trang cuối",
        "Copy" => "Sao chép",
        "Copy / Cut / Paste" => "Sao chép / Cắt / Dán",
        "Ctrl + click" => "Ctrl + bấm chuột",
        "Select more notes, or more with the lasso" => {
            "Chọn thêm ghi chú, hoặc khoanh chọn thêm"
        }
        "{n} selected" => "Đã chọn {n}",
        "{n} notes selected" => "Đã chọn {n} ghi chú",
        "New note in this folder" => "Ghi chú mới trong thư mục này",
        "Copied · {mod}+V to paste" => "Đã sao chép · {mod}+V để dán",
        "Select all / Duplicate" => "Chọn tất cả / Tạo bản sao",
        "Finish typing" => "Nhập xong văn bản",
        "I/O error" => "Lỗi đọc hoặc ghi tệp",
        "JSON error" => "Lỗi đọc dữ liệu",
        "SQLite error" => "Lỗi cơ sở dữ liệu",
        "Image error" => "Lỗi ảnh",
        "Invalid file" => "Tệp không hợp lệ",
        "Damaged file" => "Tệp bị hỏng",
        "Damaged PDF" => "PDF bị hỏng",
        "No pages available" => "Không có trang nào",
        "Enter at least one page number (e.g. 1-3, 5)" => {
            "Hãy nhập ít nhất một số trang (ví dụ 1-3, 5)"
        }
        "Invalid page range. Use numbers like 1-3, 5" => {
            "Số trang không hợp lệ. Hãy nhập như 1-3, 5"
        }
        "Page numbers must be between 1 and {total}" => "Số trang phải từ 1 đến {total}",
        "Invalid image dimensions" => "Kích thước ảnh không hợp lệ",
        "Invalid note coordinates or dimensions" => {
            "Vị trí hoặc kích thước trong ghi chú không hợp lệ"
        }
        "Invalid note page" => "Trang ghi chú không hợp lệ",
        "Invalid ink" => "Nét viết không hợp lệ",
        "Notes can only contain standard embedded images" => {
            "Ghi chú chỉ hỗ trợ ảnh nhúng thông thường"
        }
        "Unsupported note item" => "Ghi chú có nội dung không được hỗ trợ",
        "Invalid eraser data" => "Dữ liệu tẩy không hợp lệ",
        "Invalid note" => "Ghi chú không hợp lệ",
        "no pages" => "không có trang nào",
        "The Word file of a note is missing" => "Thiếu tệp Word của một ghi chú",
        "The PDF behind a page is missing" => "Thiếu tệp PDF gốc của một trang",
        "Backup contains no notes" => "Bản sao lưu không có ghi chú nào",
        "Word file is larger than 25 MB" => "Tệp Word vượt quá giới hạn 25 MB",
        "This Word file is too complex to open" => "Tệp Word này quá phức tạp để mở",
        "This Word file is too large to open" => "Tệp Word này quá lớn để mở",
        "This is not a Word document" => "Đây không phải là tài liệu Word",
        "This Word file is damaged" => "Tệp Word này bị hỏng",
        "This Word file has too much text to open" => "Tệp Word này có quá nhiều chữ để mở",
        "Word file is longer than 2,000 pages" => "Tệp Word vượt quá giới hạn 2.000 trang",
        "Unsupported embedded image" => "Ảnh nhúng không được hỗ trợ",
        "No pages to export" => "Không có trang nào để xuất",
        "FreeInk files must be smaller than 1 GB" => "Tệp FreeInk phải nhỏ hơn 1 GB",
        "File too large (75 MB limit)" => "Tệp quá lớn (tối đa 75 MB)",
        "Image exceeds the 100-megapixel import limit" => "Ảnh vượt quá giới hạn 100 megapixel",
        "Invalid image data" => "Dữ liệu ảnh không hợp lệ",
        "Could not determine local app data directory" => "Không tìm thấy thư mục dữ liệu ứng dụng",
        "Note is missing an id" => "Ghi chú thiếu mã định danh",
        "PDF exceeds the 300 MB limit" => "PDF vượt quá giới hạn 300 MB",
        "This PDF cannot be exported" => "Không thể xuất PDF này",
        "This PDF has fewer pages than the note" => "PDF này có ít trang hơn ghi chú",
        "Network error" => "Lỗi mạng",
        "Invalid release metadata" => "Không đọc được thông tin bản cập nhật",
        "Download failed" => "Tải xuống thất bại",
        "Downloaded file is empty" => "Tệp tải về bị trống",
        "{count} notes moved from the old FreeInk" => "Đã chuyển {count} ghi chú từ FreeInk cũ",
        "{count} notes copied from the other FreeInk on this computer. What you write from now on is only here." => {
            "Đã chép {count} ghi chú từ phiên bản FreeInk khác trên máy này. Từ giờ, những gì bạn viết sẽ chỉ lưu ở đây."
        }
        "The other FreeInk on this computer is open. Close it, then press OK to copy your notes to this one." => {
            "Phiên bản FreeInk khác trên máy này đang mở. Hãy đóng nó lại rồi bấm OK để chép ghi chú sang đây."
        }
        "The notes of the other FreeInk on this computer could not be copied. They are still there. Start without them?" => {
            "Không chép được ghi chú từ phiên bản FreeInk khác trên máy này. Chúng vẫn còn nguyên ở đó. Bạn có muốn mở FreeInk mà không chép sang không?"
        }
        "FreeInk {version} is ready. Windows will ask for administrator permission to install it." => {
            "FreeInk {version} đã sẵn sàng. Windows sẽ yêu cầu quyền quản trị để cài đặt."
        }
        "Update cancelled — administrator permission is required." => {
            "Chưa cài đặt — cần quyền quản trị viên để tiếp tục."
        }
        "FreeInk {version} is ready. It installs when you close the app." => {
            "FreeInk {version} đã sẵn sàng và sẽ tự cài đặt khi bạn đóng ứng dụng."
        }
        "Your latest changes could not be saved. Close anyway and lose them?" => {
            "Không thể lưu các thay đổi mới nhất. Bạn vẫn muốn đóng và mất các thay đổi đó?"
        }
        "The download is incomplete" => "Tệp tải về chưa đầy đủ",
        "Cannot read the download" => "Không đọc được tệp tải về",
        "The release has no checksum, so nothing was installed" => {
            "Bản phát hành thiếu mã kiểm tra nên chưa được cài đặt"
        }
        "The download does not match the release" => "Tệp tải về không khớp với bản phát hành",
        "Update failed" => "Cập nhật thất bại",
        "\"{title}\" was deleted on another device." => "\"{title}\" đã bị xóa trên thiết bị khác.",
        "Two devices edited the same spot in \"{title}\". Nothing was lost, but please check the page. Anything overwritten is saved under \"Earlier versions\" in the note menu." => {
            "Hai thiết bị vừa sửa cùng một chỗ trong \"{title}\". Không có gì bị mất, nhưng bạn hãy kiểm tra lại nhé. Phần bị ghi đè vẫn được giữ trong mục \"Phiên bản trước\" của ghi chú."
        }
        "{count} notes need a newer FreeInk. Update it to see their changes." => {
            "{count} ghi chú cần phiên bản FreeInk mới hơn. Hãy cập nhật để xem thay đổi."
        }
        "{count} notes are damaged in the cloud. Here they stay as they are." => {
            "{count} ghi chú trên đám mây bị lỗi. Bản trên máy này vẫn được giữ nguyên."
        }
        "Sign in to FreeInk Cloud again. Your notes are safe on this computer." => {
            "Vui lòng đăng nhập lại FreeInk Cloud. Ghi chú của bạn vẫn an toàn trên máy này."
        }
        "The server cannot be reached. Check the address and the internet connection." => {
            "Không kết nối được với máy chủ. Vui lòng kiểm tra địa chỉ và kết nối mạng."
        }
        "Your cloud storage is full. New changes will only be saved on this computer." => {
            "Dung lượng đám mây đã đầy. Các thay đổi mới sẽ chỉ lưu trên máy này."
        }
        "This version of FreeInk isn't compatible with the server. Please update both." => {
            "Phiên bản FreeInk này không tương thích với máy chủ. Vui lòng cập nhật cả hai."
        }
        "This is not the address of a server" => "Đây không phải địa chỉ của một máy chủ",
        "The user name or the password is wrong" => "Sai tên người dùng hoặc mật khẩu",
        "The password or the code is wrong" => "Sai mật khẩu hoặc mã khôi phục",
        "This user name is taken" => "Tên người dùng này đã có người sử dụng",
        "This server takes no new accounts" => "Máy chủ này tạm ngừng nhận tài khoản mới",
        "This server needs an invitation, and this one is not valid" => {
            "Máy chủ này yêu cầu lời mời và mã mời bạn nhập không hợp lệ"
        }
        "A user name has 3 to 64 letters without accents, digits or . _ - @ +" => {
            "Tên người dùng gồm 3 đến 64 ký tự: chữ không dấu, số hoặc . _ - @ +"
        }
        "Too many requests. Try again in some minutes" => {
            "Bạn thử quá nhiều lần. Vui lòng chờ vài phút rồi thử lại"
        }
        "There is no such device" => "Không tìm thấy thiết bị này",
        "Sign in again" => "Vui lòng đăng nhập lại",
        "I have written it down" => "Tôi đã lưu lại mã này",
        "Sign in" => "Đăng nhập",
        "Create account" => "Tạo tài khoản",
        "Write down your recovery code" => "Hãy lưu lại mã khôi phục",
        "If you forget your password, only this code opens your notes in the cloud again. Nobody can send you a new one. Keep it on paper or in a password manager." => {
            "Nếu quên mật khẩu, chỉ có mã này mới mở lại được ghi chú trên đám mây. Không ai cấp lại mã khác được. Hãy ghi ra giấy hoặc lưu trong trình quản lý mật khẩu."
        }
        "Keep the same notes on all your computers. They are encrypted before they leave this one, so nobody else can read them." => {
            "Dùng chung ghi chú trên mọi máy tính của bạn. Ghi chú được mã hóa trước khi gửi đi nên không ai khác đọc được."
        }
        "Your notes pass through a server. FreeInk’s server is free (invite only), or you can use a server run by someone you trust." => {
            "Ghi chú được chuyển qua máy chủ. Máy chủ của FreeInk miễn phí (cần lời mời), hoặc bạn có thể dùng máy chủ riêng của người quen."
        }
        "Ask for an invitation" => "Xin lời mời",
        "Please send me an invitation for FreeInk Cloud." => {
            "Cho mình xin lời mời dùng FreeInk Cloud."
        }
        "How this works" => "Cách hoạt động",
        "Privacy" => "Quyền riêng tư",
        "New account" => "Tài khoản mới",
        "Server address" => "Địa chỉ máy chủ",
        "User name" => "Tên người dùng",
        "New password (at least 10 characters)" => "Mật khẩu mới (ít nhất 10 ký tự)",
        "Invitation, if you have one" => "Mã mời (nếu có)",
        "Recovery code" => "Mã khôi phục",
        "I forgot my password" => "Quên mật khẩu?",
        "Back to sign in" => "Quay lại đăng nhập",
        "Recover your account" => "Khôi phục tài khoản",
        "Use your recovery code and choose a new password." => {
            "Nhập mã khôi phục của bạn và đặt mật khẩu mới."
        }
        "Server" => "Máy chủ",
        "Change" => "Đổi",
        "Show password" => "Hiện mật khẩu",
        "Hide password" => "Ẩn mật khẩu",
        "{count} of 10 characters" => "{count}/10 ký tự",
        "Password is long enough" => "Mật khẩu đã đủ dài",
        "All notes of this computer go to the cloud, and those of your other devices come here." => {
            "Toàn bộ ghi chú trên máy này sẽ được đưa lên đám mây, và ghi chú từ các thiết bị khác sẽ tải về đây."
        }
        "Your notes are on their way…" => "Đang cập nhật ghi chú…",
        "No connection. FreeInk tries again by itself." => {
            "Không có kết nối mạng. FreeInk sẽ tự thử lại sau."
        }
        "The last changes go to the cloud soon." => {
            "Các thay đổi mới nhất sẽ sớm được gửi lên đám mây."
        }
        "All notes are in the cloud." => "Tất cả ghi chú đã có trên đám mây.",
        "Check now" => "Kiểm tra ngay",
        "Space" => "Dung lượng",
        "{used} of {all}" => "{used} / {all}",
        "Devices" => "Thiết bị",
        "This computer" => "Máy này",
        "used today" => "dùng hôm nay",
        "used yesterday" => "dùng hôm qua",
        "used {days} days ago" => "dùng {days} ngày trước",
        "Sign out" => "Đăng xuất",
        "Sign out on this computer" => "Đăng xuất trên máy này",
        "Your notes stay here and in the cloud." => "Ghi chú của bạn vẫn còn ở máy này và trên đám mây.",
        "Change password…" => "Đổi mật khẩu…",
        "Change password" => "Đổi mật khẩu",
        "Current password" => "Mật khẩu hiện tại",
        "New password again" => "Nhập lại mật khẩu mới",
        "Sign out all other devices" => "Đăng xuất tất cả thiết bị khác",
        "They need the new password then. Do that if somebody else knows the old one. The recovery code stays the same." => {
            "Các thiết bị đó sẽ cần đăng nhập lại bằng mật khẩu mới. Hãy chọn mục này nếu có người khác biết mật khẩu cũ. Mã khôi phục vẫn giữ nguyên."
        }
        "The new passwords are not the same." => "Hai mật khẩu mới chưa khớp nhau.",
        "Your password is changed." => "Đã đổi mật khẩu.",
        "New recovery code…" => "Mã khôi phục mới…",
        "New recovery code" => "Mã khôi phục mới",
        "You get a new code, and the old one stops working. Do that if you lost it, or if somebody else saw it." => {
            "Bạn sẽ nhận mã mới, còn mã cũ sẽ ngừng hoạt động. Hãy làm vậy nếu bạn làm mất mã hoặc nghi ngờ có người khác đã thấy."
        }
        "Delete account…" => "Xóa tài khoản…",
        "Delete account" => "Xóa tài khoản",
        "The notes on this computer stay, and so do those on your other computers." => {
            "Ghi chú trên máy này và các máy tính khác của bạn vẫn được giữ nguyên."
        }
        "Everything in the cloud will be permanently deleted: your notes, earlier versions, and account. This cannot be undone." => {
            "Toàn bộ dữ liệu trên đám mây sẽ bị xóa vĩnh viễn: ghi chú, các phiên bản trước và tài khoản. Không thể khôi phục lại."
        }
        "First, the newest notes come here…" => "Đang tải các ghi chú mới nhất về máy trước…",
        "Perhaps not all notes of the cloud are on this computer." => {
            "Có thể máy này chưa tải đủ ghi chú từ đám mây."
        }
        "Your account is deleted. Your notes are still on this computer." => {
            "Đã xóa tài khoản. Ghi chú của bạn vẫn còn trên máy này."
        }
        "Something went wrong. Try again." => "Có lỗi xảy ra. Vui lòng thử lại.",
        "Earlier versions" => "Phiên bản trước",
        "Earlier versions…" => "Phiên bản trước…",
        "Loading earlier versions… {page} / {count}" => "Đang tải… {page} / {count}",
        "There are no earlier versions yet. Every time a change goes to the cloud, the server keeps the version before it." => {
            "Chưa có phiên bản trước nào. Mỗi khi gửi thay đổi lên đám mây, máy chủ sẽ giữ lại bản trước đó."
        }
        "{device}, not in the note" => "{device}, không còn trong ghi chú",
        "Two devices edited the same spot. Your note kept the other device's version; this is the version that was replaced." => {
            "Hai thiết bị đã sửa cùng một chỗ. Ghi chú hiện tại giữ phần của thiết bị kia, còn đây là phần đã bị thay thế."
        }
        "This version is a Word file. Restore it to read it." => {
            "Bản này là tệp Word. Hãy khôi phục để mở xem."
        }
        "Removed pages in this version: {count}" => "Số trang đã bị xóa ở bản này: {count}",
        "This will be restored as a separate note. Your current note won't be changed." => {
            "Bản này sẽ được tạo thành một ghi chú riêng. Ghi chú hiện tại vẫn giữ nguyên."
        }
        "Restore this version" => "Khôi phục bản này",
        "Restored as \"{title}\"." => "Đã khôi phục thành ghi chú \"{title}\".",
        "Share…" => "Chia sẻ…",
        "Share a note" => "Chia sẻ ghi chú",
        "Whoever has the link can open a copy of this note in FreeInk, without an account. Nobody sees what you write later." => {
            "Ai có liên kết đều mở được một bản sao của ghi chú này bằng FreeInk, không cần tài khoản. Những gì bạn viết sau đó sẽ không ai thấy."
        }
        "Links go through FreeInk Cloud. Sign in there first." => {
            "Liên kết được gửi qua FreeInk Cloud. Bạn cần đăng nhập trước."
        }
        "Copy link" => "Sao chép liên kết",
        "Link copied." => "Đã sao chép liên kết.",
        "Create link" => "Tạo liên kết",
        "Update the copy" => "Cập nhật bản sao",
        "End link" => "Gỡ liên kết",
        "After an update, the same link shows the note as it is now, for another {days} days." => {
            "Sau khi cập nhật, liên kết cũ sẽ hiện ghi chú như bây giờ, và dùng được thêm {days} ngày."
        }
        "{days} days" => "{days} ngày",
        "The link works for" => "Liên kết dùng được trong",
        "The whole PDF goes along, also pages that you deleted from the note." => {
            "Toàn bộ tệp PDF sẽ được gửi kèm, kể cả những trang bạn đã xóa khỏi ghi chú."
        }
        "Ink that you erased in part is hidden, but still in the copy. Somebody who knows how can see it." => {
            "Nét bạn chỉ tẩy một phần thì phần đã tẩy bị ẩn đi, nhưng vẫn nằm trong bản sao. Người rành kỹ thuật có thể xem lại được."
        }
        "Ends soon" => "Sắp hết hạn",
        "Works for {days} more days" => "Còn {days} ngày",
        "Shared links" => "Liên kết đã chia sẻ",
        "Shared links…" => "Liên kết đã chia sẻ…",
        "Whoever opened one before keeps their copy." => {
            "Ai đã mở trước khi bạn gỡ thì vẫn giữ bản sao của họ."
        }
        "You do not share any notes." => "Bạn chưa chia sẻ ghi chú nào.",
        "Not on this computer" => "Không có trên máy này",
        "Open note" => "Mở ghi chú",
        "Open a shared link" => "Mở liên kết chia sẻ",
        "Open a shared link…" => "Mở liên kết chia sẻ…",
        "Paste the link that somebody sent you. You get a copy of the note, and nobody sees what you write in it." => {
            "Dán liên kết người khác gửi cho bạn. Bạn sẽ có một bản sao của ghi chú, và không ai thấy những gì bạn viết vào đó."
        }
        "From {server}" => "Từ {server}",
        "This is not a whole link. Copy it again, up to the last letter." => {
            "Liên kết này chưa đầy đủ. Hãy sao chép lại, đến tận chữ cuối cùng."
        }
        "Page {done} / {all}" => "Trang {done} / {all}",
        "\"{title}\" is now in your notes." => "\"{title}\" đã có trong ghi chú của bạn.",
        "Nothing is behind this link any more. Ask for a new one." => {
            "Liên kết này không còn dùng được. Hãy xin người gửi liên kết mới."
        }
        "The server does not give it out right now. Try again later." => {
            "Máy chủ tạm thời chưa cho mở. Hãy thử lại sau."
        }
        "This note is damaged, or needs a newer FreeInk." => {
            "Ghi chú này bị hỏng, hoặc cần bản FreeInk mới hơn."
        }
        "The link shows the note as it is now." => {
            "Liên kết đang hiện ghi chú như bây giờ."
        }
        "This note is not ready for the cloud yet. Try again in a moment." => {
            "Ghi chú này chưa sẵn sàng để gửi. Hãy thử lại sau giây lát."
        }
        "This server cannot share notes." => "Máy chủ này chưa hỗ trợ chia sẻ ghi chú.",
        "This link has ended" => "Liên kết này đã hết hạn",
        "This note is deleted" => "Ghi chú này đã bị xóa",
        "You have 50 links already. End one of them first" => {
            "Bạn đã có 50 liên kết. Hãy gỡ bớt một liên kết trước"
        }
        "This note is too large for a link. It can have 200 MB and 2000 pages" => {
            "Ghi chú này quá lớn để chia sẻ. Tối đa 200 MB và 2000 trang"
        }
        "The space for your notes is full" => "Dung lượng lưu ghi chú của bạn đã đầy",
        "The note changes all the time" => {
            "Ghi chú đang thay đổi liên tục. Hãy thử lại sau"
        }
        "Deleted notes…" => "Ghi chú đã xóa…",
        "Deleted notes" => "Ghi chú đã xóa",
        "The server keeps them for a while, usually for 30 days." => {
            "Máy chủ giữ chúng một thời gian, thường là 30 ngày."
        }
        "No deleted notes." => "Không có ghi chú nào.",
        "Restore" => "Khôi phục",
        "The server does not have all of it any more." => {
            "Máy chủ không còn lưu đủ nội dung này."
        }
        "deleted today" => "xóa hôm nay",
        "deleted yesterday" => "xóa hôm qua",
        "deleted {days} days ago" => "xóa {days} ngày trước",
        "Saved on this device and in the cloud" => "Lưu trên máy này và trên đám mây",
        other => other,
    };
    mapped.to_string()
}

pub fn tr_fmt(lang: Language, key: &str, vars: &[(&str, &str)]) -> String {
    let mut out = tr(lang, key);
    for (k, v) in vars {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

/// Translate a message or error whose parts are joined like "Save failed: Invalid file: …".
/// Parts from the system stay as they are.
pub fn tr_message(lang: Language, text: &str) -> String {
    let whole = tr(lang, text);
    if whole != text {
        return whole;
    }
    if let Some(total) = text.strip_prefix("Page numbers must be between 1 and ") {
        let key = "Page numbers must be between 1 and {total}";
        return tr_fmt(lang, key, &[("total", total)]);
    }
    match text.split_once(": ") {
        Some((head, rest)) => format!("{}: {}", tr(lang, head), tr_message(lang, rest)),
        None => whole,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_en_and_vi() {
        assert_eq!(tr(Language::En, "My notes"), "My notes");
        assert_eq!(tr(Language::Vi, "My notes"), "Ghi chú của tôi");
        assert_eq!(tr(Language::Vi, "Export PDF"), "Xuất PDF");
        assert_eq!(
            tr_fmt(Language::Vi, "Saved · {file}", &[("file", "abc.freeink")]),
            "Saved · abc.freeink"
        );
        let error = "Save failed: Invalid file: disk 7";
        assert_eq!(tr_message(Language::En, error), error);
        assert_eq!(
            tr_message(Language::Vi, error),
            "Lưu thất bại: Tệp không hợp lệ: disk 7"
        );
        assert_eq!(
            tr_message(Language::Vi, "Page numbers must be between 1 and 6"),
            "Số trang phải từ 1 đến 6"
        );
    }
}

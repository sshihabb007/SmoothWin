// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use super::{MOD_ALT, MOD_CONTROL, MOD_SHIFT, Shortcut, sc};
use crate::t;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Explorer,
}

pub const TOOLS: [Tool; 1] = [Tool::Explorer];

impl Tool {
    pub fn id(self) -> &'static str {
        match self {
            Tool::Explorer => "smooth-explorer",
        }
    }
    pub fn from_id(s: &str) -> Option<Tool> {
        TOOLS.into_iter().find(|t| t.id().eq_ignore_ascii_case(s.trim()))
    }
    pub fn name(self) -> &'static str {
        match self {
            Tool::Explorer => {
                t!("Файловый менеджер (Smooth Explorer)", "File manager (Smooth Explorer)", ar: "مدير الملفات (Smooth Explorer)", ja: "ファイルマネージャー (Smooth Explorer)", pt: "Gerenciador de arquivos (Smooth Explorer)", zh: "文件管理器 (Smooth Explorer)", es: "Administrador de archivos (Smooth Explorer)", tw: "檔案管理員 (Smooth Explorer)", uk: "Файловий менеджер (Smooth Explorer)", fr: "Gestionnaire de fichiers (Smooth Explorer)", de: "Dateimanager (Smooth Explorer)", tr: "Dosya yöneticisi (Smooth Explorer)", pl: "Menedżer plików (Smooth Explorer)")
            }
        }
    }
    pub fn glyph(self) -> &'static str {
        match self {
            Tool::Explorer => "\u{E8B7}",
        }
    }
    pub fn color(self) -> u32 {
        255 | 159 << 8 | 10 << 16
    }
    pub fn is_installed(self) -> bool {
        match self {
            Tool::Explorer => std::env::current_exe().ok().is_some_and(|p| p.with_file_name("smooth-explorer.exe").is_file()),
        }
    }
}

macro_rules! actions {
    ($( $v:ident, $id:literal, $tool:ident, $global:literal, ($m:expr, $k:expr), ($ru:literal, $en:literal, $ja:literal, $pt:literal, $zh:literal, $tw:literal, $uk:literal, $es:literal, $fr:literal, $de:literal, $tr:literal, $ar:literal, $pl:literal); )*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(usize)]
        pub enum Action { $($v),* }
        pub const ALL: [Action; [$(Action::$v),*].len()] = [$(Action::$v),*];
        impl Action {
            pub fn id(self) -> &'static str { match self { $(Action::$v => $id),* } }
            pub fn tool(self) -> Tool { match self { $(Action::$v => Tool::$tool),* } }
            pub fn global(self) -> bool { match self { $(Action::$v => $global),* } }
            pub fn default(self) -> Shortcut { match self { $(Action::$v => sc($m, $k)),* } }
            pub fn label(self) -> &'static str { match self { $(Action::$v => t!($ru, $en, ja: $ja, pt: $pt, zh: $zh, es: $es, tw: $tw, uk: $uk, fr: $fr, de: $de, tr: $tr, ar: $ar, pl: $pl)),* } }
        }
    };
}

use {MOD_ALT as A, MOD_CONTROL as C, MOD_SHIFT as S};

actions! {
    ExplorerNewTab, "explorer.new_tab", Explorer, false, (C, 0x54), ("Новая вкладка", "New tab", "新しいタブ", "Nova aba", "新建标签页", "新增分頁", "Нова вкладка", "Nueva pestaña", "Nouvel onglet", "Neuer Tab", "Yeni sekme", "علامة تبويب جديدة", "Nowa karta");
    ExplorerCloseTab, "explorer.close_tab", Explorer, false, (C, 0x57), ("Закрыть вкладку", "Close tab", "タブを閉じる", "Fechar aba", "关闭标签页", "關閉分頁", "Закрити вкладку", "Cerrar pestaña", "Fermer l’onglet", "Tab schließen", "Sekmeyi kapat", "إغلاق علامة التبويب", "Zamknij kartę");
    ExplorerReopenTab, "explorer.reopen_tab", Explorer, false, (C | S, 0x54), ("Открыть закрытую вкладку", "Reopen closed tab", "閉じたタブを開く", "Reabrir aba fechada", "重新打开关闭的标签页", "重新開啟關閉的分頁", "Відкрити закриту вкладку", "Reabrir pestaña cerrada", "Rouvrir l’onglet fermé", "Geschlossenen Tab wieder öffnen", "Kapatılan sekmeyi yeniden aç", "إعادة فتح علامة التبويب المغلقة", "Otwórz ponownie zamkniętą kartę");
    ExplorerNextTab, "explorer.next_tab", Explorer, false, (C, 0x09), ("Следующая вкладка", "Next tab", "次のタブ", "Próxima aba", "下一个标签页", "下一個分頁", "Наступна вкладка", "Pestaña siguiente", "Onglet suivant", "Nächster Tab", "Sonraki sekme", "علامة التبويب التالية", "Następna karta");
    ExplorerNewFolder, "explorer.new_folder", Explorer, false, (C | S, 0x4E), ("Новая папка", "New folder", "新しいフォルダー", "Nova pasta", "新建文件夹", "新增資料夾", "Нова тека", "Nueva carpeta", "Nouveau dossier", "Neuer Ordner", "Yeni klasör", "مجلد جديد", "Nowy folder");
    ExplorerSearch, "explorer.search", Explorer, false, (C, 0x46), ("Поиск в папке", "Search", "検索", "Pesquisar", "搜索", "搜尋", "Пошук у теці", "Buscar", "Rechercher", "Suchen", "Ara", "البحث", "Szukaj");
    ExplorerAddress, "explorer.address", Explorer, false, (C, 0x4C), ("Адресная строка", "Address bar", "アドレスバー", "Barra de endereços", "地址栏", "位址列", "Адресний рядок", "Barra de direcciones", "Barre d’adresse", "Adressleiste", "Adres çubuğu", "شريط العناوين", "Pasek adresu");
    ExplorerToggleHidden, "explorer.toggle_hidden", Explorer, false, (C, 0x48), ("Скрытые файлы", "Hidden files", "隠しファイル", "Arquivos ocultos", "显示/隐藏隐藏文件", "顯示/隱藏隱藏檔案", "Приховані файли", "Archivos ocultos", "Fichiers masqués", "Ausgeblendete Dateien", "Gizli dosyalar", "الملفات المخفية", "Ukryte pliki");
    ExplorerToggleView, "explorer.toggle_view", Explorer, false, (C, 0x4D), ("Список / эскизы", "List / thumbnails", "一覧 / サムネイル", "Lista / miniaturas", "列表/缩略图视图", "清單 / 縮圖", "Список / ескізи", "Lista / miniaturas", "Liste / miniatures", "Liste / Miniaturansichten", "Liste / küçük resimler", "قائمة / صور مصغرة", "Lista / miniatury");
    ExplorerRename, "explorer.rename", Explorer, false, (0, 0x71), ("Переименовать", "Rename", "名前の変更", "Renomear", "重命名", "重新命名", "Перейменувати", "Renombrar", "Renommer", "Umbenennen", "Yeniden adlandır", "إعادة تسمية", "Zmień nazwę");
    ExplorerDelete, "explorer.delete", Explorer, false, (0, 0x2E), ("Удалить", "Delete", "削除", "Excluir", "删除", "刪除", "Видалити", "Eliminar", "Supprimer", "Löschen", "Sil", "حذف", "Usuń");
    ExplorerUndo, "explorer.undo", Explorer, false, (C, 0x5A), ("Отменить действие", "Undo", "元に戻す", "Desfazer", "撤销", "復原", "Скасувати дію", "Deshacer", "Annuler", "Rückgängig", "Geri al", "تراجع", "Cofnij");
    ExplorerRedo, "explorer.redo", Explorer, false, (C, 0x59), ("Повторить действие", "Redo", "やり直す", "Refazer", "重做", "重做", "Повторити дію", "Rehacer", "Rétablir", "Wiederholen", "Yinele", "إعادة", "Ponów");
    ExplorerCopyPath, "explorer.copy_path", Explorer, false, (C | S, 0x43), ("Копировать путь", "Copy path", "パスをコピー", "Copiar caminho", "复制路径", "複製路徑", "Копіювати шлях", "Copiar ruta", "Copier le chemin", "Pfad kopieren", "Yolu kopyala", "نسخ المسار", "Kopiuj ścieżkę");
    ExplorerPasteShortcut, "explorer.paste_shortcut", Explorer, false, (C | S, 0x56), ("Вставить ярлык", "Paste shortcut", "ショートカットの貼り付け", "Colar atalho", "粘贴快捷方式", "貼上捷徑", "Вставити ярлик", "Pegar acceso directo", "Coller le raccourci", "Verknüpfung einfügen", "Kısayol yapıştır", "لصق الاختصار", "Wklej skrót");
    ExplorerRefresh, "explorer.refresh", Explorer, false, (0, 0x74), ("Обновить", "Refresh", "更新", "Atualizar", "刷新", "重新整理", "Оновити", "Actualizar", "Actualiser", "Aktualisieren", "Yenile", "التحديث", "Odśwież");
    ExplorerQuickLook, "explorer.quick_look", Explorer, false, (0, 0x20), ("Быстрый просмотр", "Quick look", "クイックルック", "Visualização rápida", "快速预览", "快速預覽", "Швидкий перегляд", "Vista rápida", "Aperçu rapide", "Schnellansicht", "Hızlı bakış", "معاينة سريعة", "Szybki podgląd");
    ExplorerParent, "explorer.parent", Explorer, false, (0, 0x08), ("На уровень вверх", "Up one folder", "上のフォルダーへ", "Subir uma pasta", "返回上级文件夹", "移至上一層資料夾", "На рівень угору", "Subir una carpeta", "Dossier parent", "Übergeordneter Ordner", "Üst klasör", "الصعود مجلدًا واحدًا", "Folder wyżej");
    ExplorerBack, "explorer.back", Explorer, false, (A, 0x25), ("Назад", "Back", "戻る", "Voltar", "后退", "上一頁", "Назад", "Atrás", "Précédent", "Zurück", "Geri", "رجوع", "Wstecz");
    ExplorerForward, "explorer.forward", Explorer, false, (A, 0x27), ("Вперёд", "Forward", "進む", "Avançar", "前进", "下一頁", "Уперед", "Adelante", "Suivant", "Vorwärts", "İleri", "إلى الأمام", "Dalej");
    ExplorerProperties, "explorer.properties", Explorer, false, (A, 0x0D), ("Свойства", "Properties", "プロパティ", "Propriedades", "属性", "內容", "Властивості", "Propiedades", "Propriétés", "Eigenschaften", "Özellikler", "خصائص", "Właściwości");
    ExplorerFullscreen, "explorer.fullscreen", Explorer, false, (0, 0x7A), ("Во весь экран", "Fullscreen", "全画面表示", "Tela cheia", "全屏", "全螢幕", "На весь екран", "Pantalla completa", "Plein écran", "Vollbild", "Tam ekran", "ملء الشاشة", "Pełny ekran");
}

pub type Table = [Shortcut; ALL.len()];

pub fn defaults() -> Table {
    ALL.map(Action::default)
}

pub fn parse_table(text: &str) -> Table {
    let mut t = defaults();
    for l in text.lines() {
        let l = l.trim().trim_start_matches('\u{FEFF}');
        if l.starts_with('#') {
            continue;
        }
        let Some((id, v)) = l.split_once('=') else { continue };
        if let Some(a) = ALL.into_iter().find(|a| a.id() == id.trim()) {
            if let Some(s) = Shortcut::parse(v, a.global()) {
                t[a as usize] = s;
            }
        }
    }
    t
}

pub fn template_text(t: &Table) -> String {
    let mut out = String::from(
        "# Smooth Explorer keyboard shortcuts\n\
         # Remove the leading '#' on a line to set a shortcut, or set it to 'none' to disable.\n\
         # Example: explorer.refresh = F9\n",
    );
    for tool in TOOLS {
        out.push_str(&format!("\n# [{}]\n", tool.id()));
        for &act in &ALL {
            if act.tool() == tool {
                out.push_str(&format!("# {} = {}\n", act.id(), t[act as usize].format()));
            }
        }
    }
    out
}

pub fn format_table(t: &Table) -> String {
    ALL.into_iter().filter(|a| t[*a as usize] != a.default()).map(|a| format!("{} = {}\n", a.id(), t[a as usize].format())).collect()
}

pub fn conflict_for(act: Action, s: Shortcut, t: &Table, only_installed: bool) -> Option<Action> {
    if s.is_none() {
        return None;
    }
    ALL.into_iter().find(|&o| o != act && t[o as usize] == s && (act.global() || o.global() || act.tool() == o.tool()) && (!only_installed || o.tool().is_installed()))
}

use crate::*;

const OPEN_WIN_EXPLORER_ID: i32 = 71;

fn open_win_explorer_label() -> &'static str {
    t!(
        "Открыть в проводнике Windows",
        "Open in Windows Explorer",
        de: "Im Windows-Explorer öffnen",
        fr: "Ouvrir dans l’Explorateur Windows",
        es: "Abrir en el Explorador de Windows",
        pt: "Abrir no Explorador de Arquivos",
        zh: "在 Windows 资源管理器中打开",
        tw: "在 Windows 檔案總管中開啟",
        ja: "Windows エクスプローラーで開く",
        ko: "Windows 파일 탐색기에서 열기",
        pl: "Otwórz w Eksploratorze Windows",
        uk: "Відкрити у Провіднику Windows",
        tr: "Windows Gezgini'nde aç",
        ar: "فتح في مستكشف Windows",
        cs: "Otevřít v Průzkumníku Windows"
    )
}

fn open_in_windows_explorer(dir: &Path) {
    let mut cmd = std::process::Command::new("explorer.exe");
    if !this_pc(dir) && !is_home(dir) && dir.is_absolute() && zipx::split_zip(dir).is_none() && !sh::is_portable(&dir.to_path_buf()) {
        cmd.arg(dir);
    }
    let _ = cmd.spawn();
}

fn use_shell_bg(full_menu: bool, from_right_click: bool, real_dir: bool) -> bool {
    full_menu && from_right_click && real_dir
}

fn is_real_folder_bg(dir: &Path, searching: bool) -> bool {
    !searching && !no_folder(dir) && !is_bin(dir) && zipx::split_zip(dir).is_none() && !sh::is_portable(&dir.to_path_buf()) && dir.is_absolute() && dir.is_dir()
}

#[allow(unsafe_op_in_unsafe_fn)]
unsafe fn try_shell_bg(h: HWND, dir: &Path, at: Option<POINT>) -> bool {
    if sh::is_busy() {
        return false;
    }
    let extra = [(MENU_OPEN_WIN_EXPLORER, open_win_explorer_label()), (MENU_BG_FULL, full_menu_label())];
    match sh::show_folder_bg(h, dir, &extra, at) {
        Ok(sh::MenuChoice::Custom(id)) if id == MENU_OPEN_WIN_EXPLORER => open_in_windows_explorer(dir),
        Ok(sh::MenuChoice::Custom(id)) if id == MENU_BG_FULL => flip_marker(&full_menu_marker()),
        Ok(sh::MenuChoice::Custom(id)) if id == MENU_PROPERTIES => properties(&dir.to_path_buf()),
        Ok(sh::MenuChoice::Paste) => {
            paste_here(h, &dir.to_path_buf());
            reload(h);
        }
        Ok(sh::MenuChoice::Shell { mutates }) => {
            if mutates {
                record_unsupported();
            }
            reload(h);
        }
        Ok(_) => {}
        Err(_) => return false,
    }
    true
}

#[allow(unsafe_op_in_unsafe_fn)]
pub(crate) unsafe fn bg_menu(h: HWND, at: Option<POINT>) {
    let dir = cur_dir();
    if this_pc(&dir) {
        let menu = CreatePopupMenu();
        menu::item(
            menu,
            1,
            "\u{E72C}",
            t!("Обновить", "Refresh", ar: "التحديث", ja: "最新の情報に更新", pt: "Atualizar", zh: "刷新", es: "Actualizar", de: "Aktualisieren", fr: "Actualiser", tr: "Yenile", tw: "重新整理", uk: "Оновити", pl: "Odśwież"),
            false,
        );
        let views = CreatePopupMenu();
        viewmode::append(views);
        menu::submenu(menu, "\u{E890}", viewmode::title(), views);
        start_dir::append(menu, &dir);
        menu::sep(menu);
        menu::item(menu, OPEN_WIN_EXPLORER_ID as usize, "\u{E8A7}", open_win_explorer_label(), false);
        match menu::track(h, menu) as usize {
            0 => {}
            1 => {
                ui::nav_refresh();
                reload_kept(h);
            }
            id if id == OPEN_WIN_EXPLORER_ID as usize => open_in_windows_explorer(&dir),
            id if (ownstyle::FIRST..=ownstyle::LAST).contains(&id) => ownstyle::pick(h, id),
            id if (start_dir::FIRST..=start_dir::LAST).contains(&id) => start_dir::pick(h, id, &dir),
            id => viewmode::pick(h, id),
        }
        return;
    }
    let real_dir = is_real_folder_bg(&dir, ui::searching());
    let from_right_click = at.is_some();
    if use_shell_bg(full_menu_marker().exists(), from_right_click, real_dir) && try_shell_bg(h, &dir, at) {
        return;
    }
    let menu_at = at.or_else(|| {
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        Some(pt)
    });
    let m = CreatePopupMenu();
    let paste_lbl = t!("Вставить", "Paste", ar: "لصق", ja: "貼り付け", pt: "Colar", zh: "粘贴", es: "Pegar", de: "Einfügen", fr: "Coller", tr: "Yapıştır", tw: "貼上", uk: "Вставити", pl: "Wklej");
    let new = CreatePopupMenu();
    let choices = newfile::populate(new);
    menu::submenu(m, "\u{E710}", new_label(), new);
    if sh::can_paste() {
        menu::item(m, 3, "\u{E77F}", paste_lbl, false);
    }
    if sh::can_paste_link() && !in_zip() {
        menu::item(m, 48, "\u{E71B}", paste_shortcut_label(), false);
    }
    super::undo::menu::append(m);
    if console_dir(&dir) {
        let term = CreatePopupMenu();
        menu::item(term, 17, "\u{E756}", cmd_label(), false);
        menu::item(term, 33, "\u{E7EF}", cmd_admin_label(), false);
        menu::item(term, 34, "\u{E7EF}", ps_admin_label(), false);
        if wt().is_some() {
            menu::item(term, 18, "\u{E756}", term_label(), false);
        }
        if code().is_some() {
            menu::item(term, 19, "\u{E943}", code_label(), false);
        }
        menu::submenu(
            m,
            "\u{E756}",
            t!("Терминал", "Terminal", ar: "الوحدة الطرفية", ja: "ターミナル", pt: "Terminal", zh: "在终端中打开", es: "Terminal", de: "Terminal", fr: "Terminal", tr: "Terminal", tw: "在終端機中開啟", uk: "Термінал", pl: "Terminal"),
            term,
        );
    }
    menu::sep(m);
    let sort = CreatePopupMenu();
    let (col, asc) = (SORT_COL.load(Relaxed), SORT_ASC.load(Relaxed));
    let cols = [
        (0usize, "\u{E8D2}", t!("По имени", "Name", ar: "الاسم", ja: "名前", pt: "Nome", zh: "名称", es: "Nombre", fr: "Nom", tr: "Ad", tw: "名稱", uk: "За назвою", de: "Name", pl: "Nazwa")),
        (
            1,
            "\u{E787}",
            t!("По дате изменения", "Date modified", ar: "تاريخ التعديل", ja: "更新日時", pt: "Data de modificação", zh: "修改日期", es: "Fecha de modificación", de: "Änderungsdatum", fr: "Date de modification", tr: "Değiştirilme tarihi", tw: "修改日期", uk: "За датою зміни", pl: "Data modyfikacji"),
        ),
        (2, "\u{E7C3}", t!("По типу", "Type", ar: "النوع", ja: "種類", pt: "Tipo", zh: "类型", es: "Tipo", de: "Typ", tr: "Tür", tw: "類型", uk: "За типом", pl: "Typ")),
        (
            3,
            "\u{E9D9}",
            t!("По размеру", "Size", ar: "الحجم", ja: "サイズ", pt: "Tamanho", zh: "大小", es: "Tamaño", de: "Größe", fr: "Taille", tr: "Boyut", tw: "大小", uk: "За розміром", pl: "Rozmiar"),
        ),
    ];
    for (c, glyph, lbl) in cols {
        menu::item(sort, 20 + c, glyph, lbl, col == c);
    }
    menu::sep(sort);
    menu::item(
        sort,
        30,
        "\u{E74A}",
        t!("По возрастанию", "Ascending", ar: "تصاعدي", ja: "昇順", pt: "Crescente", zh: "升序", es: "Ascendente", de: "Aufsteigend", fr: "Croissant", tr: "Artan", tw: "遞增", uk: "За зростанням", pl: "Rosnąco"),
        asc,
    );
    menu::item(
        sort,
        31,
        "\u{E74B}",
        t!("По убыванию", "Descending", ar: "تنازلي", ja: "降順", pt: "Decrescente", zh: "遞減", es: "Descendente", de: "Absteigend", fr: "Décroissant", tr: "Azalan", tw: "遞減", uk: "За спаданням", pl: "Malejąco"),
        !asc,
    );
    menu::sep(sort);
    menu::item(
        sort,
        14,
        "\u{E8B7}",
        t!("Папки сверху", "Folders first", ar: "المجلدات أولًا", ja: "フォルダーを先頭に表示", pt: "Pastas primeiro", zh: "文件夹优先", es: "Carpetas primero", de: "Ordner zuerst", fr: "Dossiers en premier", tr: "Önce klasörler", tw: "資料夾優先", uk: "Теки зверху", pl: "Najpierw foldery"),
        !mixed_marker().exists(),
    );
    if !ui::searching() && !this_pc(&dir) {
        menu::item(
            sort,
            65,
            "\u{E8B3}",
            t!("Так во всех папках", "Use this order in all folders", ar: "استخدام هذا الترتيب في كل المجلدات", ja: "すべてのフォルダーに適用", pt: "Usar esta ordem em todas as pastas", zh: "应用到所有文件夹", cs: "Použít ve všech složkách", es: "Usar este orden en todas las carpetas", de: "Diese Sortierung für alle Ordner", fr: "Utiliser ce tri dans tous les dossiers", tr: "Tüm klasörlerde bu sıralamayı kullan", tw: "套用到所有資料夾", ko: "모든 폴더에 적용", uk: "Так в усіх теках", pl: "Użyj tej kolejności we wszystkich folderach"),
            false,
        );
    }
    let views = CreatePopupMenu();
    viewmode::append(views);
    menu::submenu(m, "\u{E890}", viewmode::title(), views);
    menu::submenu(
        m,
        "\u{E8CB}",
        t!("Сортировка", "Sort by", ar: "فرز حسب", ja: "並べ替え", pt: "Classificar por", zh: "排序方式", es: "Ordenar por", de: "Sortieren nach", fr: "Trier par", tr: "Sırala", tw: "排序方式", uk: "Сортування", pl: "Sortuj według"),
        sort,
    );
    selmenu::append(m);
    menu::item(
        m,
        15,
        "\u{E91B}",
        t!("Предпросмотр при наведении", "Preview on hover", ar: "معاينة عند التمرير", ja: "ポイントしてプレビュー", pt: "Pré-visualizar ao passar o mouse", zh: "悬停预览", es: "Vista previa al pasar el ratón", de: "Vorschau beim Zeigen", fr: "Aperçu au survol", tr: "Üzerine gelince önizle", tw: "滑鼠游標停留時預覽", uk: "Попередній перегляд при наведенні", pl: "Podgląd po najechaniu"),
        !preview::is_off(),
    );
    menu::item(
        m,
        16,
        "\u{E7B3}",
        t!("Скрытые элементы", "Hidden items", ar: "العناصر المخفية", ja: "隠しファイル", pt: "Itens ocultos", zh: "隐藏的项目", es: "Elementos ocultos", de: "Ausgeblendete Elemente", fr: "Éléments masqués", tr: "Gizli öğeler", tw: "隱藏的項目", uk: "Приховані елементи", pl: "Ukryte elementy"),
        SHOW_HIDDEN.load(Relaxed),
    );
    if SHOW_HIDDEN.load(Relaxed) {
        menu::item(
            m,
            66,
            "\u{E72E}",
            t!("Защищённые системные файлы", "Protected operating system files", ar: "ملفات نظام التشغيل المحمية", ja: "保護されたオペレーティング システム ファイル", pt: "Arquivos protegidos do sistema operacional", zh: "受保护的操作系统文件", cs: "Chráněné soubory operačního systému", es: "Archivos protegidos del sistema operativo", de: "Geschützte Systemdateien", fr: "Fichiers protégés du système d’exploitation", tr: "Korunan işletim sistemi dosyaları", tw: "受保護的作業系統檔案", ko: "보호된 운영 체제 파일", uk: "Захищені системні файли", pl: "Chronione pliki systemu operacyjnego"),
            SHOW_SYSTEM.load(Relaxed),
        );
    }
    menu::item(
        m,
        13,
        "\u{E81C}",
        t!("Группировать по дате", "Group by date", ar: "تجميع حسب التاريخ", ja: "日付でグループ化", pt: "Agrupar por data", zh: "按日期分组", es: "Agrupar por fecha", de: "Nach Datum gruppieren", fr: "Grouper par date", tr: "Tarihe göre grupla", tw: "依日期分組", uk: "Групувати за датою", pl: "Grupuj według daty"),
        group_by(&dir) == Some(Group::Date),
    );
    menu::item(
        m,
        58,
        "\u{E7C3}",
        t!("Группировать по типу", "Group by type", ar: "تجميع حسب النوع", ja: "種類でグループ化", pt: "Agrupar por tipo", zh: "按类型分组", es: "Agrupar por tipo", de: "Nach Typ gruppieren", fr: "Grouper par type", tr: "Türe göre grupla", tw: "依類型分組", ko: "유형별로 그룹화", uk: "Групувати за типом", pl: "Grupuj według typu"),
        group_by(&dir) == Some(Group::Type),
    );
    menu::item(
        m,
        32,
        "\u{E737}",
        t!("Все папки в одном окне", "All folders in one window", ar: "كل المجلدات في نافذة واحدة", ja: "すべてのフォルダーを 1 つのウィンドウで", pt: "Todas as pastas em uma janela", zh: "所有文件夹使用同一窗口", es: "Todas las carpetas en una ventana", de: "Alle Ordner in einem Fenster", fr: "Tous les dossiers dans une seule fenêtre", tr: "Tüm klasörler tek pencerede", tw: "所有資料夾使用同一視窗", uk: "Усі теки в одному вікні", pl: "Wszystkie foldery w jednym oknie"),
        single_marker().exists(),
    );
    start_dir::append(m, &dir);
    smart::add_menu(m);
    if !smart::enabled() {
        menu::item(
            m,
            47,
            "\u{E9D9}",
            t!("Автовычисление размеров папок", "Auto-calculate folder sizes", ar: "حساب أحجام المجلدات تلقائيًا", ja: "フォルダーサイズを自動計算", pt: "Calcular tamanho das pastas automaticamente", zh: "自动计算文件夹大小", es: "Calcular tamaño de carpetas automáticamente", de: "Ordnergrößen automatisch berechnen", fr: "Calculer automatiquement la taille des dossiers", tr: "Klasör boyutlarını otomatik hesapla", tw: "自動計算資料夾大小", ko: "폴더 크기 자동 계산", cs: "Automaticky počítat velikost složek", uk: "Автоматично обчислювати розміри тек", pl: "Automatycznie obliczaj rozmiary folderów"),
            auto_sizes_marker().exists(),
        );
    }
    menu::item(
        m,
        49,
        "\u{E8B7}",
        t!("Открывать .zip файлы приложением по умолчанию", "Open .zip files with the default app", ar: "فتح ملفات .zip بالتطبيق الافتراضي", ja: ".zip ファイルを既定のアプリで開く", pt: "Abrir arquivos .zip com o aplicativo padrão", zh: "使用默认应用打开 .zip 文件", cs: "Otevírat soubory .zip ve výchozí aplikaci", es: "Abrir archivos .zip con la aplicación predeterminada", de: ".zip-Dateien mit der Standard-App öffnen", fr: "Ouvrir les fichiers .zip avec l’application par défaut", tr: ".zip dosyalarını varsayılan uygulamayla aç", tw: "使用預設應用程式開啟 .zip 檔案", ko: "기본 앱으로 .zip 파일 열기", uk: "Відкривати .zip файли програмою за замовчуванням", pl: "Otwieraj pliki .zip w domyślnej aplikacji"),
        zip_default_app(),
    );
    menu::item(m, 63, "\u{E74D}", ask_delete::label(), ask_delete::on());
    menu::item(m, 70, "\u{E74D}", ask_delete::permanent_default_label(), ask_delete::permanent_default_yes());
    menu::item(m, 57, "\u{E712}", full_menu_label(), full_menu_marker().exists());
    menu::sep(m);
    if can_calc_folder_sizes(&dir) && ST.with_borrow(|st| st.rows.iter().chain(st.hidden.iter().flatten()).any(|r| r.dir && !r.hdr)) {
        menu::item(m, 46, "\u{E9D9}", calc_all_sizes_label(), false);
    }
    menu::item(
        m,
        4,
        "\u{E72C}",
        t!("Обновить", "Refresh", ar: "التحديث", ja: "最新の情報に更新", pt: "Atualizar", zh: "刷新", es: "Actualizar", de: "Aktualisieren", fr: "Actualiser", tr: "Yenile", tw: "重新整理", uk: "Оновити", pl: "Odśwież"),
        false,
    );
    menu::item(m, OPEN_WIN_EXPLORER_ID as usize, "\u{E8A7}", open_win_explorer_label(), false);
    menu::item(
        m,
        5,
        "\u{E946}",
        t!("Свойства", "Properties", ar: "خصائص", ja: "プロパティ", pt: "Propriedades", zh: "属性", es: "Propiedades", de: "Eigenschaften", fr: "Propriétés", tr: "Özellikler", tw: "內容", uk: "Властивості", pl: "Właściwości"),
        false,
    );
    if real_dir {
        menu::item(m, MENU_MORE as usize, "\u{E712}", more_label(), false);
    }
    let id = menu::track_at(h, m, at);
    if choices.run_at(h, id, at) {
        return;
    }
    let dir = cur_dir();
    match id {
        OPEN_WIN_EXPLORER_ID => return open_in_windows_explorer(&dir),
        601..=607 => return smart::command(h, id as usize),
        46 => {
            calc_dir_folder_sizes(h, false, None);
            return;
        }
        47 => {
            flip_marker(&auto_sizes_marker());
            if auto_sizes_marker().exists() {
                maybe_auto_calc_folder_sizes(h, &dir);
            } else {
                cancel_dir_sizes();
            }
            return;
        }
        _ if (viewmode::FIRST..=date_format::LAST).contains(&(id as usize)) => return viewmode::pick(h, id as usize),
        _ if (selmenu::ALL..=selmenu::INVERT).contains(&(id as usize)) => return selmenu::pick(id as usize),
        _ if (ownstyle::FIRST..=ownstyle::LAST).contains(&(id as usize)) => return ownstyle::pick(h, id as usize),
        _ if (start_dir::FIRST..=start_dir::LAST).contains(&(id as usize)) => return start_dir::pick(h, id as usize, &dir),
        49 => return flip_marker(&zip_default_marker()),
        63 => return ask_delete::flip(),
        70 => return ask_delete::flip_permanent_default(),
        57 => return flip_marker(&full_menu_marker()),
        16 => toggle_show_hidden(),
        66 => toggle_show_system(),
        17 => open_cmd(&dir),
        33 | 34 => return open_admin(h, &dir, id == 34),
        20..=23 | 30 | 31 if ui::searching() => {
            let (col, asc) = if id < 30 { (id as usize - 20, SORT_ASC.load(Relaxed)) } else { (SORT_COL.load(Relaxed), id == 30) };
            return sort_column(h, ST.with_borrow(|st| st.list), col, asc);
        }
        20..=23 => {
            SORT_COL.store(id as usize - 20, Relaxed);
            folders::remember_sort(h, &dir);
        }
        30 | 31 => {
            SORT_ASC.store(id == 30, Relaxed);
            folders::remember_sort(h, &dir);
        }
        65 => folders::sort_everywhere(h),
        13 => flip_group(&dir, Group::Date),
        58 => flip_group(&dir, Group::Type),
        14 => flip_marker(&mixed_marker()),
        15 => {
            flip_marker(&preview::off_marker());
            preview::reset_off_cache();
        }
        18 => open_term(h, &dir),
        19 => open_code(h, std::slice::from_ref(&dir)),
        32 => flip_marker(&single_marker()),
        3 => return paste_here(h, &dir),
        48 => {
            let made = paste_shortcuts(h, &dir);
            reload(h);
            if !made.is_empty() {
                select_paths(&made);
            }
            return;
        }
        28 => return undo_last(h),
        29 => return redo_last(h),
        5 => properties(&dir),
        id if id == MENU_MORE as i32 && real_dir => {
            try_shell_bg(h, &dir, menu_at);
            return;
        }
        _ => {}
    }
    if id != 0 {
        reload_kept(h);
    }
    if id == 23 {
        calc_dir_folder_sizes(h, true, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_windows_menu_applies_only_to_right_clicked_real_folders() {
        assert!(use_shell_bg(true, true, true));
        assert!(!use_shell_bg(false, true, true));
        assert!(!use_shell_bg(true, false, true));
        assert!(!use_shell_bg(true, true, false));
        assert!(!use_shell_bg(false, false, false));
    }

    #[test]
    fn real_folder_bg_excludes_virtual_zip_and_search_views() {
        let dir = std::env::temp_dir().join(format!("rx-real-folder-bg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let zip_inner = dir.join("archive.zip").join("sub");
        fs::write(dir.join("archive.zip"), b"PK").unwrap();

        assert!(is_real_folder_bg(&dir, false));
        assert!(!is_real_folder_bg(&dir, true));
        assert!(!is_real_folder_bg(Path::new(THIS_PC), false));
        assert!(!is_real_folder_bg(Path::new(BIN), false));
        assert!(!is_real_folder_bg(&zip_inner, false));
        assert!(!is_real_folder_bg(&PathBuf::from(sh::PORTABLE).join("Phone"), false));
        assert!(!is_real_folder_bg(&dir.join("missing"), false));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bg_menu_ids_are_disjoint_from_viewmode_and_ownstyle() {
        let bg_ids: &[usize] = &[1, 3, 4, 5, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 30, 31, 32, 33, 34, 46, 47, 48, 49, 57, 58, 63, 65, 66, 70, OPEN_WIN_EXPLORER_ID as usize];
        for &id in bg_ids {
            assert!(!(viewmode::FIRST..=date_format::LAST).contains(&id), "bg_menu id {id} collides with viewmode");
            assert!(!(ownstyle::FIRST..=ownstyle::LAST).contains(&id), "bg_menu id {id} collides with ownstyle");
        }
        assert!((viewmode::FIRST..=date_format::LAST).contains(&viewmode::ICONS_ONLY));
        assert!(!(ownstyle::FIRST..=ownstyle::LAST).contains(&viewmode::ICONS_ONLY));
        assert!((viewmode::FIRST..=date_format::LAST).contains(&viewmode::SHORTCUT_ARROWS));
        assert!(!(ownstyle::FIRST..=ownstyle::LAST).contains(&viewmode::SHORTCUT_ARROWS));
    }
}

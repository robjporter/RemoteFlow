//! Native macOS pasteboard access. Called on Tauri's main thread.
use objc2_app_kit::{
    NSPasteboard, NSPasteboardContentsOptions, NSPasteboardTypeFileURL, NSPasteboardTypeString,
};
use objc2_foundation::{NSString, NSURL};

pub(super) fn read_text(board: &NSPasteboard) -> String {
    // These are immutable AppKit constants, available on all supported macOS versions.
    board
        .stringForType(unsafe { NSPasteboardTypeString })
        .map(|text| text.to_string())
        .unwrap_or_default()
}

pub(super) fn write_text(board: &NSPasteboard, text: &str, secret: bool) -> Result<isize, String> {
    if secret {
        // Keep passwords out of Universal Clipboard (cross-device sync).
        board.prepareForNewContentsWithOptions(NSPasteboardContentsOptions::CurrentHostOnly);
    } else {
        board.clearContents();
    }
    if !board.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString }) {
        return Err("Could not write to the macOS clipboard".into());
    }
    if secret {
        // Conventional marker respected by clipboard managers that support it.
        if !board.setString_forType(
            &NSString::from_str(""),
            &NSString::from_str("org.nspasteboard.ConcealedType"),
        ) {
            board.clearContents();
            return Err("Could not mark the clipboard content as confidential".into());
        }
    }
    Ok(board.changeCount())
}

pub(super) fn clear_secret(board: &NSPasteboard, change_count: isize, secret: &str) {
    if board.changeCount() == change_count && *zeroize::Zeroizing::new(read_text(board)) == secret {
        board.clearContents();
    }
}

pub(super) fn read_files(board: &NSPasteboard) -> Vec<String> {
    let mut paths = Vec::new();
    let home = dirs::home_dir();
    if let Some(items) = board.pasteboardItems() {
        for item in items.iter() {
            let Some(raw) = item.stringForType(unsafe { NSPasteboardTypeFileURL }) else {
                continue;
            };
            let Some(url) = NSURL::URLWithString(&raw) else {
                continue;
            };
            if !url.isFileURL() {
                continue;
            }
            let Some(path) = url.path() else { continue };
            let path = path.to_string();
            let p = std::path::Path::new(&path);
            if p.is_absolute()
                && p.parent().is_some()
                && home.as_deref() != Some(p)
                && p.exists()
                && !paths.contains(&path)
            {
                paths.push(path);
            }
        }
    }
    paths
}

pub(super) async fn on_main<T: Send + 'static>(
    app: &tauri::AppHandle,
    operation: impl FnOnce(&NSPasteboard) -> T + Send + 'static,
) -> Result<T, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.run_on_main_thread(move || {
        objc2::rc::autoreleasepool(|_| {
            let _ = tx.send(operation(&NSPasteboard::generalPasteboard()));
        });
    })
    .map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finder_file_urls_are_decoded_and_filtered() {
        use objc2::runtime::ProtocolObject;
        use objc2_app_kit::{NSPasteboardItem, NSPasteboardWriting};
        use objc2_foundation::NSArray;
        objc2::rc::autoreleasepool(|_| {
            let dir = std::env::temp_dir().join(format!("rf-clipboard-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir(&dir).unwrap();
            let file = dir.join("space # café.txt");
            std::fs::write(&file, "test").unwrap();
            let board = NSPasteboard::pasteboardWithUniqueName();
            let file_url = NSURL::fileURLWithPath(&NSString::from_str(file.to_str().unwrap()));
            let folder_url = NSURL::fileURLWithPath(&NSString::from_str(dir.to_str().unwrap()));
            let urls = [
                file_url.absoluteString().unwrap(),
                folder_url.absoluteString().unwrap(),
                file_url.absoluteString().unwrap(),
                NSString::from_str("file:///"),
                NSString::from_str("https://example.com/"),
                NSURL::fileURLWithPath(&NSString::from_str(dir.join("missing").to_str().unwrap()))
                    .absoluteString()
                    .unwrap(),
                NSURL::fileURLWithPath(&NSString::from_str(
                    dirs::home_dir().unwrap().to_str().unwrap(),
                ))
                .absoluteString()
                .unwrap(),
            ];
            let items: Vec<_> = urls
                .iter()
                .map(|url| {
                    let item = NSPasteboardItem::new();
                    assert!(item.setString_forType(url, unsafe { NSPasteboardTypeFileURL }));
                    item
                })
                .collect();
            let objects: Vec<&ProtocolObject<dyn NSPasteboardWriting>> = items
                .iter()
                .map(|item| ProtocolObject::from_ref(&**item))
                .collect();
            assert!(board.writeObjects(&NSArray::from_slice(&objects)));
            let paths = read_files(&board);
            assert_eq!(paths.len(), 2);
            // AppKit may normalize Unicode filenames to decomposed form.
            // Verify file identity, not the spelling of equivalent Unicode paths.
            use std::os::unix::fs::MetadataExt;
            assert_eq!(
                std::fs::metadata(&paths[0]).unwrap().ino(),
                std::fs::metadata(&file).unwrap().ino()
            );
            assert_eq!(
                std::fs::metadata(&paths[1]).unwrap().ino(),
                std::fs::metadata(&dir).unwrap().ino()
            );
            board.clearContents();
            std::fs::remove_dir_all(dir).unwrap();
        });
    }

    #[test]
    fn native_text_and_secret_lifecycle() {
        objc2::rc::autoreleasepool(|_| {
            // A private pasteboard leaves the user's clipboard untouched.
            let board = NSPasteboard::pasteboardWithUniqueName();
            let text = "Zażółć 🦀\nquotes: '\" and tabs\t";
            write_text(&board, text, false).unwrap();
            assert_eq!(read_text(&board), text);
            let count = write_text(&board, "password", true).unwrap();
            clear_secret(&board, count, "password");
            assert_eq!(read_text(&board), "");
            let old = write_text(&board, "password", true).unwrap();
            write_text(&board, "password", false).unwrap();
            clear_secret(&board, old, "password");
            assert_eq!(read_text(&board), "password");
            let count = write_text(&board, "password", true).unwrap();
            write_text(&board, "new content", false).unwrap();
            clear_secret(&board, count, "password");
            assert_eq!(read_text(&board), "new content");
            board.clearContents();
        });
    }
}

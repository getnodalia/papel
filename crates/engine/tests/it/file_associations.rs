//! The files Papel opens are the files its installers say it opens: the Linux desktop entry, the
//! macOS document types and the Windows registrations all name PDF, and a PDF really opens, takes
//! an edit and opens again from the bytes Papel saves. PDF's MIME type and extension belong to
//! the desktop (shared-mime-info), so the Linux MIME package defines nothing of its own.

use std::path::Path;
use std::sync::Arc;

use papel_engine::{AddedText, Edit, Session};

/// What a double-click in the file manager is meant to open: (extension, MIME type).
const ASSOCIATED: &[(&str, &str)] = &[("pdf", "application/pdf")];

fn packaging(path: &str) -> String {
    let full = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging").join(path);
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("{}: {e}", full.display()))
}

#[test]
fn every_installer_names_every_associated_extension() {
    let plist = packaging("macos/Info.plist.in");
    let wix = packaging("windows/papel.wxs");
    let mime = packaging("linux/dev.danielmiguelt.Papel.mime.xml");
    for (ext, _) in ASSOCIATED {
        assert!(plist.contains(&format!("<string>{ext}</string>")), "Info.plist.in: .{ext}");
        assert!(wix.contains(&format!("Software\\Classes\\.{ext}\\OpenWithProgids")), "papel.wxs: .{ext}");
        assert!(wix.contains(&format!("SupportedTypes\" Name=\".{ext}\"")), "papel.wxs SupportedTypes: .{ext}");
    }
    // PDF is the desktop's own type: a package of ours must not redefine it.
    assert!(!mime.contains("<mime-type"), "the MIME package should define no type of its own");
}

#[test]
fn the_desktop_entry_lists_every_associated_mime_type() {
    let desktop = packaging("linux/dev.danielmiguelt.Papel.desktop");
    let line = desktop.lines().find_map(|l| l.strip_prefix("MimeType=")).expect("MimeType=");
    let plist = packaging("macos/Info.plist.in");
    for (_, mime) in ASSOCIATED {
        assert!(line.split(';').any(|m| m == *mime), "desktop: {mime}");
        assert!(plist.contains(&format!("<string>{mime}</string>")), "Info.plist.in: {mime}");
    }
}

#[test]
fn every_associated_format_papel_opens_saves_and_opens_again() {
    let session = Session::new();
    let pdf = session.create_blank(595.0, 842.0, 3).unwrap();
    assert!(pdf.starts_with(b"%PDF-"), "a new document is a PDF");

    let mut session = Session::new();
    let id = session.open("book.pdf", None, pdf.clone(), None).unwrap();
    session
        .apply(id, Edit::AddText { page: 0, text: AddedText { text: "Hello Papel".into(), rect: [72.0, 300.0, 250.0, 330.0], ..Default::default() } })
        .unwrap();
    let saved: Arc<Vec<u8>> = session.save_bytes(id).unwrap();
    assert!(saved.starts_with(&pdf), "an incremental save keeps the original bytes");

    let mut reopened = Session::new();
    let id = reopened.open("saved.pdf", None, saved.clone(), None).unwrap();
    assert_eq!(reopened.page_count_of("saved.pdf", &saved).unwrap(), 3, "all pages come back");
    assert_eq!(reopened.save_bytes(id).unwrap().as_slice(), saved.as_slice(), "nothing changed on reopening");
}

#[test]
fn a_file_that_is_not_a_pdf_is_refused_without_a_crash() {
    let mut session = Session::new();
    let junk = Arc::new(b"not a pdf at all".to_vec());
    assert!(session.open("fake.pdf", None, junk, None).is_err());
}

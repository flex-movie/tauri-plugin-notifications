//! The number on the taskbar icon of a packaged app.

use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{BadgeNotification, BadgeUpdateManager};
use windows::core::HSTRING;

/// Shows `count` on the taskbar icon; 0 takes the number away. Windows draws "99+" above 99.
///
/// The badge belongs to the package, not to the process: it stays when the app closes, and a `wns/badge` push from the server writes the same
/// one. Needs package identity, the caller checks it.
pub fn set(count: u32) -> windows::core::Result<()> {
    let updater = BadgeUpdateManager::CreateBadgeUpdaterForApplication()?;
    if count == 0 {
        return updater.Clear();
    }
    let xml = XmlDocument::new()?;
    xml.LoadXml(&HSTRING::from(format!("<badge value=\"{count}\"/>")))?;
    updater.Update(&BadgeNotification::CreateBadgeNotification(&xml)?)
}

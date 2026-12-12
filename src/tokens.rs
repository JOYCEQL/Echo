//! Shared visual scale for Echo UI typography, controls, spacing, and corners.
//! Document content typography (body, headings, code blocks) stays in the editor.

/// UI typography scale in logical points.
pub mod text {
    /// Micro badges, keycaps, section overlines, compact hints.
    pub const XS: f32 = 11.;
    /// Secondary captions, metadata, helper text, compact buttons.
    pub const SM: f32 = 12.;
    /// Default UI copy, navigation items, menu items, standard buttons, breadcrumbs.
    pub const BASE: f32 = 13.;
    /// Emphasized row titles, form inputs, setting item titles.
    pub const MD: f32 = 14.;
    /// Empty-state headings, brand titles, alert/notice titles.
    pub const LG: f32 = 16.;
    /// Modal dialog titles, prominent stat counters.
    pub const XL: f32 = 20.;
    /// Full-page section titles (Settings).
    pub const PAGE: f32 = 26.;
}

/// Unified font weights.
pub mod weight {
    pub const REGULAR: f32 = 400.;
    pub const MEDIUM: f32 = 500.;
    pub const SEMIBOLD: f32 = 600.;
}

/// Corner radius scale.
pub mod radius {
    pub const XS: f32 = 4.;
    pub const SM: f32 = 6.;
    pub const MD: f32 = 8.;
    pub const LG: f32 = 10.;
    pub const XL: f32 = 12.;
    pub const CARD: f32 = 14.;
    pub const DIALOG: f32 = 16.;
}

/// Control dimensions, paddings, gaps, and icon sizes.
pub mod control {
    // Compact inline/toolbar buttons (code header, table add, rich preview bar, chips, breadcrumbs)
    pub const BTN_SM_H: f32 = 24.;
    pub const BTN_SM_PX: f32 = 8.;
    pub const BTN_SM_GAP: f32 = 4.;
    pub const BTN_SM_ICON: f32 = 13.;

    // Standard buttons (settings actions, trash actions, preference menus, segmented controls)
    pub const BTN_MD_H: f32 = 32.;
    pub const BTN_MD_PX: f32 = 12.;
    pub const BTN_MD_GAP: f32 = 6.;
    pub const BTN_MD_ICON: f32 = 14.;

    // Prominent dialog buttons
    pub const BTN_LG_H: f32 = 36.;
    pub const BTN_LG_PX: f32 = 16.;
    pub const BTN_LG_MIN_W: f32 = 72.;
    pub const BTN_LG_GAP: f32 = 8.;

    // Square icon-only buttons
    pub const ICON_BTN_SM: f32 = 24.;
    pub const ICON_BTN_MD: f32 = 28.;
    pub const ICON_BTN_LG: f32 = 32.;

    // Standard icon sizes
    pub const ICON_XS: f32 = 12.;
    pub const ICON_SM: f32 = 14.;
    pub const ICON_MD: f32 = 16.;
    pub const ICON_LG: f32 = 18.;

    // Form inputs & selects
    pub const FIELD_MD_H: f32 = 36.;
    pub const FIELD_MD_PX: f32 = 12.;
    pub const FIELD_LG_H: f32 = 40.;
    pub const FIELD_LG_PX: f32 = 12.;

    // Popover menus & list rows
    pub const MENU_PADDING: f32 = 6.;
    pub const MENU_GAP: f32 = 2.;
    pub const MENU_ITEM_H: f32 = 32.;
    pub const MENU_ITEM_PX: f32 = 8.;
    pub const MENU_ITEM_GAP: f32 = 8.;
    pub const MENU_ITEM_ICON: f32 = 15.;

    // Compact floating toolbars
    pub const BAR_PADDING: f32 = 4.;
    pub const BAR_GAP: f32 = 2.;
}

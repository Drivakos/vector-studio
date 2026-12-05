//! Command registry and the workspace layout file that the menus are built from.
//!
//! The layout lists every command id the full product will have. Ids that map to a
//! [`Command`] are live; all others render disabled until they are implemented.

use serde::Deserialize;

use vs_core::raster::EffectKind;
use vs_core::{Align, Distribute, Order, Shaping};

use crate::dockers::DockerKind;

pub const DEFAULT_LAYOUT_JSON: &str = include_str!("../layout/workspace.json");

/// What View › Snap To turns on and off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SnapTarget {
    Grid,
    Guidelines,
    Objects,
    Page,
    Pixels,
}

impl SnapTarget {
    pub const ALL: [SnapTarget; 5] = [SnapTarget::Pixels, SnapTarget::Grid, SnapTarget::Guidelines, SnapTarget::Objects, SnapTarget::Page];

    /// The View › Snap To label.
    pub fn label(self) -> &'static str {
        match self {
            SnapTarget::Grid => "Document Grid",
            SnapTarget::Guidelines => "Guidelines",
            SnapTarget::Objects => "Objects",
            SnapTarget::Page => "Page",
            SnapTarget::Pixels => "Pixels",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Command {
    NewDocument,
    NewFromTemplate,
    SaveAsTemplate,
    ExportForWeb,
    ExportPrintPdf,
    DocumentOptions,
    Open,
    /// Close (and Close All: there is one drawing open).
    Close,
    Revert,
    Save,
    SaveAs,
    Import,
    Export,
    Print,
    PrintMerge,
    DocumentProperties,
    Undo,
    Redo,
    Repeat,
    Cut,
    Copy,
    Paste,
    PasteSpecial,
    Delete,
    Duplicate,
    Clone,
    SelectAll,
    SelectAllNodes,
    SelectAllText,
    SelectAllGuidelines,
    CopyProperties,
    StepRepeat,
    FindReplace,
    Align(Align),
    CenterToPage,
    Distribute(Distribute),
    Order(Order),
    ConvertToCurves,
    Group,
    Ungroup,
    UngroupAll,
    Lock,
    Unlock,
    UnlockAll,
    Shape(Shaping),
    Combine,
    BreakApart,
    JoinCurves,
    /// Object > Overprint Fill / Overprint Outline: on and off.
    Overprint(vs_core::OverprintPart),
    SimulateOverprints,
    ProofColors,
    ConvertOutline,
    ConvertText,
    EditText,
    Glyphs,
    ChangeCase,
    TextStatistics,
    TextProperties,
    ToggleNonprinting,
    Columns,
    Bullets,
    DropCap,
    Tabs,
    FitTextToPath,
    StraightenText,
    AlignToBaseline,
    ClipPlaceInside,
    ClipExtract,
    ClipEdit,
    /// Make the selection into empty PowerClip frames.
    ClipEmptyFrame,
    /// Put contents being edited back in their PowerClip (property bar button).
    ClipFinishEdit,
    SymmetryNew,
    SymmetryEdit,
    SymmetryRemove,
    SymbolNew,
    SymbolEdit,
    SymbolRevert,
    SymbolManager,
    /// End Edit Symmetry or Edit Symbol (property bar button).
    GroupFinishEdit,
    AddPerspective,
    DrawInPerspective,
    /// Copy Effect > Perspective From: waits for the click on the source.
    CopyPerspective,
    /// Clear Effect: removes every effect (perspective, shadows, contour, blend, envelope and the rest).
    ClearEffect,
    /// Effects > Artistic Media: the tool, with the current stroke on the selected curves.
    ArtisticMedia,
    /// Effects > Blend, Contour, Envelope and Extrude: their interactive tool.
    UseTool(crate::toolbox::Tool),
    TableCreate,
    TextToTable,
    TableToText,
    TableRowAbove,
    TableRowBelow,
    TableColumnLeft,
    TableColumnRight,
    TableMergeCells,
    TableSplitRows,
    TableSplitColumns,
    ObjectProperties,
    ConvertToBitmap,
    Resample,
    /// Trim the selected bitmaps' transparent edges.
    CropBitmap,
    /// Trace the selected bitmaps at once, with Outline Trace's last settings.
    QuickTrace,
    /// Open the Outline Trace or Centerline Trace window.
    TraceBitmap(vs_core::trace::TraceMethod),
    InsertQrCode,
    InsertBarcode,
    /// A bitmap effect of the Effects menu.
    BitmapEffect(EffectKind),
    ZoomIn,
    ZoomOut,
    ZoomToPage,
    ZoomActualSize,
    ToggleRulers,
    ToggleGrid,
    ViewMode(vs_render::ViewMode),
    FullScreenPreview,
    PageSorter,
    ToggleGuidelines,
    ToggleAlignmentGuides,
    ToggleDynamicGuides,
    ToggleSnap(SnapTarget),
    ToggleStatusBar,
    TogglePalette,
    InsertPage,
    InsertPageBefore,
    DuplicatePage,
    DeletePage,
    PreviousPage,
    NextPage,
    SwitchOrientation,
    RenamePage,
    GoToPage,
    InsertPageNumber,
    PageBackground,
    ToggleDocker(DockerKind),
    ToggleDockers,
    ResetWorkspace,
    About,
    CheckForUpdates,
    ToggleCheckUpdates,
}

impl Command {
    pub fn from_id(id: &str) -> Option<Self> {
        use Command::*;
        Some(match id {
            "file.new" => NewDocument,
            "file.open" => Open,
            "file.close" | "file.close_all" => Close,
            "file.revert" => Revert,
            "file.new_from_template" => NewFromTemplate,
            "file.save_as_template" => SaveAsTemplate,
            "file.export_web" => ExportForWeb,
            "file.export_print" => ExportPrintPdf,
            "layout.document_options" => DocumentOptions,
            "file.save" => Save,
            "file.save_as" => SaveAs,
            "file.import" => Import,
            "file.export" => Export,
            "file.print" => Print,
            "file.print_merge" => PrintMerge,
            "file.document_properties" => DocumentProperties,
            "edit.undo" => Undo,
            "edit.redo" => Redo,
            "edit.repeat" => Repeat,
            "edit.cut" => Cut,
            "edit.copy" => Copy,
            "edit.paste" => Paste,
            "edit.paste_special" => PasteSpecial,
            "edit.delete" => Delete,
            "edit.duplicate" => Duplicate,
            "edit.clone" => Clone,
            "edit.select_all_objects" => SelectAll,
            "edit.select_all_nodes" => SelectAllNodes,
            "edit.select_all_text" => SelectAllText,
            "edit.select_all_guidelines" => SelectAllGuidelines,
            "edit.copy_properties" => CopyProperties,
            "edit.step_repeat" => StepRepeat,
            "edit.find_replace" => FindReplace,
            "object.align_left" => Align(vs_core::Align::Left),
            "object.align_right" => Align(vs_core::Align::Right),
            "object.align_top" => Align(vs_core::Align::Top),
            "object.align_bottom" => Align(vs_core::Align::Bottom),
            "object.align_center_h" => Align(vs_core::Align::CenterHorizontal),
            "object.align_center_v" => Align(vs_core::Align::CenterVertical),
            "object.center_to_page" => CenterToPage,
            "object.to_front" => Order(vs_core::Order::ToFront),
            "object.to_back" => Order(vs_core::Order::ToBack),
            "object.forward" => Order(vs_core::Order::Forward),
            "object.backward" => Order(vs_core::Order::Backward),
            "object.reverse_order" => Order(vs_core::Order::Reverse),
            "object.distribute_left" => Distribute(vs_core::Distribute::Left),
            "object.distribute_center_h" => Distribute(vs_core::Distribute::CenterHorizontal),
            "object.distribute_right" => Distribute(vs_core::Distribute::Right),
            "object.distribute_spacing_h" => Distribute(vs_core::Distribute::SpacingHorizontal),
            "object.distribute_top" => Distribute(vs_core::Distribute::Top),
            "object.distribute_center_v" => Distribute(vs_core::Distribute::CenterVertical),
            "object.distribute_bottom" => Distribute(vs_core::Distribute::Bottom),
            "object.distribute_spacing_v" => Distribute(vs_core::Distribute::SpacingVertical),
            "object.convert_to_curves" => ConvertToCurves,
            "object.group" => Group,
            "object.ungroup" => Ungroup,
            "object.ungroup_all" => UngroupAll,
            "object.lock" => Lock,
            "object.unlock" => Unlock,
            "object.unlock_all" => UnlockAll,
            "object.weld" => Shape(Shaping::Weld),
            "object.trim" => Shape(Shaping::Trim),
            "object.intersect" => Shape(Shaping::Intersect),
            "object.simplify" => Shape(Shaping::Simplify),
            "object.front_minus_back" => Shape(Shaping::FrontMinusBack),
            "object.back_minus_front" => Shape(Shaping::BackMinusFront),
            "object.boundary" => Shape(Shaping::Boundary),
            "object.combine" => Combine,
            "object.break_apart" => BreakApart,
            "object.join_curves" => JoinCurves,
            "object.overprint_fill" => Overprint(vs_core::OverprintPart::Fill),
            "object.overprint_outline" => Overprint(vs_core::OverprintPart::Outline),
            "view.simulate_overprints" => SimulateOverprints,
            "view.proof_colors" => ProofColors,
            "object.convert_outline" => ConvertOutline,
            "text.convert" => ConvertText,
            "text.edit" => EditText,
            "text.glyphs" => Glyphs,
            "text.change_case" => ChangeCase,
            "text.statistics" => TextStatistics,
            "text.properties" => TextProperties,
            "text.show_nonprinting" => ToggleNonprinting,
            "text.columns" => Columns,
            "text.bullets" => Bullets,
            "text.drop_cap" => DropCap,
            "text.tabs" => Tabs,
            "text.fit_to_path" => FitTextToPath,
            "text.straighten" => StraightenText,
            "text.align_baseline" => AlignToBaseline,
            "object.clip_place_inside" => ClipPlaceInside,
            "object.clip_extract" => ClipExtract,
            "object.clip_edit" => ClipEdit,
            "object.clip_empty_frame" => ClipEmptyFrame,
            "object.symmetry_new" => SymmetryNew,
            "object.symmetry_edit" => SymmetryEdit,
            "object.symmetry_remove" => SymmetryRemove,
            "object.symbol_new" => SymbolNew,
            "object.symbol_edit" => SymbolEdit,
            "object.symbol_revert" => SymbolRevert,
            "object.symbol_manager" => SymbolManager,
            "object.add_perspective" => AddPerspective,
            "object.draw_in_perspective" => DrawInPerspective,
            "object.copy_perspective" => CopyPerspective,
            "object.clear_effect" => ClearEffect,
            "fx.artistic_media" => ArtisticMedia,
            "fx.blend" => UseTool(crate::toolbox::Tool::Blend),
            "fx.contour" => UseTool(crate::toolbox::Tool::Contour),
            "fx.envelope" => UseTool(crate::toolbox::Tool::Envelope),
            "fx.extrude" => UseTool(crate::toolbox::Tool::Extrude),
            "table.create" => TableCreate,
            "table.text_to_table" => TextToTable,
            "table.table_to_text" => TableToText,
            "table.row_above" => TableRowAbove,
            "table.row_below" => TableRowBelow,
            "table.column_left" => TableColumnLeft,
            "table.column_right" => TableColumnRight,
            "table.merge_cells" => TableMergeCells,
            "table.split_rows" => TableSplitRows,
            "table.split_columns" => TableSplitColumns,
            "object.properties" => ObjectProperties,
            "bitmap.convert" => ConvertToBitmap,
            "object.insert_qr" => InsertQrCode,
            "object.insert_barcode" => InsertBarcode,
            "bitmap.resample" => Resample,
            "bitmap.crop" => CropBitmap,
            "bitmap.quick_trace" => QuickTrace,
            "bitmap.outline_trace" => TraceBitmap(vs_core::trace::TraceMethod::Outline),
            "bitmap.centerline_trace" => TraceBitmap(vs_core::trace::TraceMethod::Centerline),
            "bitmap.adjustment_lab" => BitmapEffect(EffectKind::AdjustmentLab),
            "bitmap.remove_background" => BitmapEffect(EffectKind::RemoveBackground),
            "fx.auto_adjust" => BitmapEffect(EffectKind::AutoAdjust),
            "fx.tone_curve" => BitmapEffect(EffectKind::ToneCurve),
            "bitmap.color_mask" => BitmapEffect(EffectKind::ColorMask),
            "bitmap.straighten" => BitmapEffect(EffectKind::Straighten),
            "fx.brightness_contrast" => BitmapEffect(EffectKind::BrightnessContrast),
            "fx.color_balance" => BitmapEffect(EffectKind::ColorBalance),
            "fx.hue_saturation" => BitmapEffect(EffectKind::HueSaturation),
            "fx.grayscale" => BitmapEffect(EffectKind::Grayscale),
            "fx.gaussian_blur" => BitmapEffect(EffectKind::GaussianBlur),
            "fx.motion_blur" => BitmapEffect(EffectKind::MotionBlur),
            "fx.radial_blur" => BitmapEffect(EffectKind::RadialBlur),
            "fx.smart_blur" => BitmapEffect(EffectKind::SmartBlur),
            "fx.pixelate" => BitmapEffect(EffectKind::Pixelate),
            "fx.ripple" => BitmapEffect(EffectKind::Ripple),
            "fx.swirl" => BitmapEffect(EffectKind::Swirl),
            "fx.wind" => BitmapEffect(EffectKind::Wind),
            "fx.add_noise" => BitmapEffect(EffectKind::AddNoise),
            "fx.remove_noise" => BitmapEffect(EffectKind::RemoveNoise),
            "fx.sharpen" => BitmapEffect(EffectKind::Sharpen),
            "fx.unsharp_mask" => BitmapEffect(EffectKind::UnsharpMask),
            "view.zoom_in" => ZoomIn,
            "view.zoom_out" => ZoomOut,
            "view.zoom_page" => ZoomToPage,
            "view.zoom_actual" => ZoomActualSize,
            "view.rulers" => ToggleRulers,
            "view.grid" => ToggleGrid,
            "view.mode_wireframe" => ViewMode(vs_render::ViewMode::Wireframe),
            "view.mode_normal" => ViewMode(vs_render::ViewMode::Normal),
            "view.mode_enhanced" => ViewMode(vs_render::ViewMode::Enhanced),
            "view.mode_pixels" => ViewMode(vs_render::ViewMode::Pixels),
            "view.full_screen_preview" => FullScreenPreview,
            "view.page_sorter" => PageSorter,
            "view.guidelines" => ToggleGuidelines,
            "view.alignment_guides" => ToggleAlignmentGuides,
            "view.dynamic_guides" => ToggleDynamicGuides,
            "view.snap_grid" => ToggleSnap(SnapTarget::Grid),
            "view.snap_guidelines" => ToggleSnap(SnapTarget::Guidelines),
            "view.snap_objects" => ToggleSnap(SnapTarget::Objects),
            "view.snap_page" => ToggleSnap(SnapTarget::Page),
            "view.snap_pixels" => ToggleSnap(SnapTarget::Pixels),
            "view.status_bar" => ToggleStatusBar,
            "view.color_palette" => TogglePalette,
            "layout.insert_page" => InsertPage,
            "layout.insert_page_before" => InsertPageBefore,
            "layout.duplicate_page" => DuplicatePage,
            "layout.delete_page" => DeletePage,
            "layout.prev_page" => PreviousPage,
            "layout.next_page" => NextPage,
            "layout.switch_orientation" => SwitchOrientation,
            "layout.rename_page" => RenamePage,
            "layout.go_to_page" => GoToPage,
            "layout.page_numbers" => InsertPageNumber,
            "layout.page_background" => PageBackground,
            "window.docker.properties" => ToggleDocker(DockerKind::Properties),
            "window.docker.objects" => ToggleDocker(DockerKind::Objects),
            "window.docker.pages" => ToggleDocker(DockerKind::Pages),
            "window.docker.transform" => ToggleDocker(DockerKind::Transform),
            "window.docker.align" => ToggleDocker(DockerKind::AlignDistribute),
            "window.docker.step_repeat" => ToggleDocker(DockerKind::StepRepeat),
            "window.docker.find_replace" => ToggleDocker(DockerKind::FindReplace),
            "window.docker.color" => ToggleDocker(DockerKind::Color),
            "window.docker.color_proof" => ToggleDocker(DockerKind::ColorProof),
            "window.show_dockers" => ToggleDockers,
            "window.reset_workspace" => ResetWorkspace,
            "help.about" => About,
            "help.check_updates" => CheckForUpdates,
            "help.check_updates_automatically" => ToggleCheckUpdates,
            _ => return None,
        })
    }

    /// Every live command, for coverage checks.
    #[cfg(test)]
    pub const ALL: &'static [Command] = &[
        Command::NewDocument,
        Command::NewFromTemplate,
        Command::SaveAsTemplate,
        Command::ExportForWeb,
        Command::ExportPrintPdf,
        Command::DocumentOptions,
        Command::Open,
        Command::Close,
        Command::Revert,
        Command::Save,
        Command::SaveAs,
        Command::Import,
        Command::Export,
        Command::Print,
        Command::PrintMerge,
        Command::DocumentProperties,
        Command::Undo,
        Command::Redo,
        Command::Repeat,
        Command::Cut,
        Command::Copy,
        Command::Paste,
        Command::PasteSpecial,
        Command::Delete,
        Command::Duplicate,
        Command::Clone,
        Command::SelectAll,
        Command::SelectAllNodes,
        Command::SelectAllText,
        Command::SelectAllGuidelines,
        Command::CopyProperties,
        Command::StepRepeat,
        Command::FindReplace,
        Command::Align(Align::Left),
        Command::Align(Align::Right),
        Command::Align(Align::Top),
        Command::Align(Align::Bottom),
        Command::Align(Align::CenterHorizontal),
        Command::Align(Align::CenterVertical),
        Command::CenterToPage,
        Command::Order(Order::ToFront),
        Command::Order(Order::ToBack),
        Command::Order(Order::Forward),
        Command::Order(Order::Backward),
        Command::Order(Order::Reverse),
        Command::Distribute(Distribute::Left),
        Command::Distribute(Distribute::CenterHorizontal),
        Command::Distribute(Distribute::Right),
        Command::Distribute(Distribute::SpacingHorizontal),
        Command::Distribute(Distribute::Top),
        Command::Distribute(Distribute::CenterVertical),
        Command::Distribute(Distribute::Bottom),
        Command::Distribute(Distribute::SpacingVertical),
        Command::ConvertToCurves,
        Command::Group,
        Command::Ungroup,
        Command::UngroupAll,
        Command::Lock,
        Command::Unlock,
        Command::UnlockAll,
        Command::Shape(Shaping::Weld),
        Command::Shape(Shaping::Trim),
        Command::Shape(Shaping::Intersect),
        Command::Shape(Shaping::Simplify),
        Command::Shape(Shaping::FrontMinusBack),
        Command::Shape(Shaping::BackMinusFront),
        Command::Shape(Shaping::Boundary),
        Command::Combine,
        Command::BreakApart,
        Command::JoinCurves,
        Command::Overprint(vs_core::OverprintPart::Fill),
        Command::Overprint(vs_core::OverprintPart::Outline),
        Command::SimulateOverprints,
        Command::ProofColors,
        Command::ConvertOutline,
        Command::ConvertText,
        Command::EditText,
        Command::Glyphs,
        Command::ChangeCase,
        Command::TextStatistics,
        Command::TextProperties,
        Command::ToggleNonprinting,
        Command::Columns,
        Command::Bullets,
        Command::DropCap,
        Command::Tabs,
        Command::FitTextToPath,
        Command::StraightenText,
        Command::AlignToBaseline,
        Command::ClipPlaceInside,
        Command::ClipExtract,
        Command::ClipEdit,
        Command::ClipEmptyFrame,
        Command::SymmetryNew,
        Command::SymmetryEdit,
        Command::SymmetryRemove,
        Command::SymbolNew,
        Command::SymbolEdit,
        Command::SymbolRevert,
        Command::SymbolManager,
        Command::AddPerspective,
        Command::DrawInPerspective,
        Command::CopyPerspective,
        Command::ClearEffect,
        Command::ArtisticMedia,
        Command::UseTool(crate::toolbox::Tool::Blend),
        Command::UseTool(crate::toolbox::Tool::Contour),
        Command::UseTool(crate::toolbox::Tool::Envelope),
        Command::UseTool(crate::toolbox::Tool::Extrude),
        Command::TableCreate,
        Command::TextToTable,
        Command::TableToText,
        Command::TableRowAbove,
        Command::TableRowBelow,
        Command::TableColumnLeft,
        Command::TableColumnRight,
        Command::TableMergeCells,
        Command::TableSplitRows,
        Command::TableSplitColumns,
        Command::ObjectProperties,
        Command::ConvertToBitmap,
        Command::Resample,
        Command::CropBitmap,
        Command::QuickTrace,
        Command::TraceBitmap(vs_core::trace::TraceMethod::Outline),
        Command::TraceBitmap(vs_core::trace::TraceMethod::Centerline),
        Command::InsertQrCode,
        Command::InsertBarcode,
        Command::BitmapEffect(EffectKind::AutoAdjust),
        Command::BitmapEffect(EffectKind::BrightnessContrast),
        Command::BitmapEffect(EffectKind::ColorBalance),
        Command::BitmapEffect(EffectKind::HueSaturation),
        Command::BitmapEffect(EffectKind::Grayscale),
        Command::BitmapEffect(EffectKind::GaussianBlur),
        Command::BitmapEffect(EffectKind::MotionBlur),
        Command::BitmapEffect(EffectKind::RadialBlur),
        Command::BitmapEffect(EffectKind::SmartBlur),
        Command::BitmapEffect(EffectKind::Pixelate),
        Command::BitmapEffect(EffectKind::Ripple),
        Command::BitmapEffect(EffectKind::Swirl),
        Command::BitmapEffect(EffectKind::Wind),
        Command::BitmapEffect(EffectKind::AddNoise),
        Command::BitmapEffect(EffectKind::RemoveNoise),
        Command::BitmapEffect(EffectKind::Sharpen),
        Command::BitmapEffect(EffectKind::UnsharpMask),
        Command::BitmapEffect(EffectKind::ToneCurve),
        Command::BitmapEffect(EffectKind::ColorMask),
        Command::BitmapEffect(EffectKind::Straighten),
        Command::BitmapEffect(EffectKind::AdjustmentLab),
        Command::BitmapEffect(EffectKind::RemoveBackground),
        Command::ZoomIn,
        Command::ZoomOut,
        Command::ZoomToPage,
        Command::ZoomActualSize,
        Command::ToggleRulers,
        Command::ToggleGrid,
        Command::ViewMode(vs_render::ViewMode::Wireframe),
        Command::ViewMode(vs_render::ViewMode::Normal),
        Command::ViewMode(vs_render::ViewMode::Enhanced),
        Command::ViewMode(vs_render::ViewMode::Pixels),
        Command::FullScreenPreview,
        Command::PageSorter,
        Command::ToggleGuidelines,
        Command::ToggleAlignmentGuides,
        Command::ToggleDynamicGuides,
        Command::ToggleSnap(SnapTarget::Grid),
        Command::ToggleSnap(SnapTarget::Guidelines),
        Command::ToggleSnap(SnapTarget::Objects),
        Command::ToggleSnap(SnapTarget::Page),
        Command::ToggleSnap(SnapTarget::Pixels),
        Command::ToggleStatusBar,
        Command::TogglePalette,
        Command::InsertPage,
        Command::InsertPageBefore,
        Command::DuplicatePage,
        Command::DeletePage,
        Command::PreviousPage,
        Command::NextPage,
        Command::SwitchOrientation,
        Command::RenamePage,
        Command::GoToPage,
        Command::InsertPageNumber,
        Command::PageBackground,
        Command::ToggleDocker(DockerKind::Properties),
        Command::ToggleDocker(DockerKind::Objects),
        Command::ToggleDocker(DockerKind::Pages),
        Command::ToggleDocker(DockerKind::Transform),
        Command::ToggleDocker(DockerKind::AlignDistribute),
        Command::ToggleDocker(DockerKind::StepRepeat),
        Command::ToggleDocker(DockerKind::FindReplace),
        Command::ToggleDocker(DockerKind::Color),
        Command::ToggleDocker(DockerKind::ColorProof),
        Command::ToggleDockers,
        Command::ResetWorkspace,
        Command::About,
        Command::CheckForUpdates,
        Command::ToggleCheckUpdates,
    ];
}

/// Commands whose shortcuts the canvas key handler owns, so text fields keep these keys
/// (copy/paste/undo inside a field must not act on objects). Menus show them without
/// registering a native key equivalent.
pub const FIELD_SAFE_IDS: &[&str] = &[
    "edit.undo",
    "edit.redo",
    "edit.cut",
    "edit.copy",
    "edit.paste",
    "edit.select_all_objects",
];

#[derive(Clone, Debug, Deserialize)]
pub struct Layout {
    pub menus: Vec<Menu>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MenuRole {
    #[default]
    None,
    Window,
    Help,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Menu {
    pub label: String,
    #[serde(default)]
    pub role: MenuRole,
    pub items: Vec<MenuItem>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum MenuItem {
    Command(CommandItem),
    Submenu { label: String, items: Vec<MenuItem> },
    /// Written as `"-"` in the layout file (checked by tests).
    Separator(#[allow(dead_code)] String),
}

#[derive(Clone, Debug, Deserialize)]
pub struct CommandItem {
    pub cmd: String,
    pub label: String,
    #[serde(default)]
    pub shortcut: Option<String>,
    #[serde(default)]
    pub checkable: bool,
}

impl Layout {
    pub fn load_default() -> Self {
        serde_json::from_str(DEFAULT_LAYOUT_JSON).expect("built-in workspace.json is valid")
    }

    /// Every command item in the menus, depth first.
    pub fn command_items(&self) -> Vec<&CommandItem> {
        fn walk<'a>(items: &'a [MenuItem], out: &mut Vec<&'a CommandItem>) {
            for item in items {
                match item {
                    MenuItem::Command(c) => out.push(c),
                    MenuItem::Submenu { items, .. } => walk(items, out),
                    MenuItem::Separator(_) => {}
                }
            }
        }
        let mut out = Vec::new();
        for menu in &self.menus {
            walk(&menu.items, &mut out);
        }
        out
    }
}

/// Parse "CmdOrCtrl+Shift+S" style shortcuts into an egui shortcut.
pub fn parse_shortcut(text: &str) -> Option<egui::KeyboardShortcut> {
    let mut modifiers = egui::Modifiers::NONE;
    let mut key = None;
    for part in text.split('+') {
        match part.to_ascii_lowercase().as_str() {
            "cmdorctrl" | "cmd" | "ctrl" => modifiers |= egui::Modifiers::COMMAND,
            "shift" => modifiers |= egui::Modifiers::SHIFT,
            "alt" | "option" => modifiers |= egui::Modifiers::ALT,
            "" => key = Some(egui::Key::Minus), // "CmdOrCtrl+-" splits into an empty part
            "=" => key = Some(egui::Key::Equals),
            "-" => key = Some(egui::Key::Minus),
            "pageup" => key = Some(egui::Key::PageUp),
            "pagedown" => key = Some(egui::Key::PageDown),
            "return" | "enter" => key = Some(egui::Key::Enter),
            "delete" => key = Some(egui::Key::Delete),
            other => key = egui::Key::from_name(&other.to_ascii_uppercase())
                .or_else(|| egui::Key::from_name(other)),
        }
    }
    key.map(|k| egui::KeyboardShortcut::new(modifiers, k))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn default_layout_parses_and_separators_are_dashes() {
        let layout = Layout::load_default();
        assert!(layout.menus.len() >= 10);
        fn check(items: &[MenuItem]) {
            for item in items {
                match item {
                    MenuItem::Separator(s) => assert_eq!(s, "-"),
                    MenuItem::Submenu { items, .. } => check(items),
                    MenuItem::Command(_) => {}
                }
            }
        }
        for menu in &layout.menus {
            check(&menu.items);
        }
    }

    #[test]
    fn command_ids_are_unique() {
        let layout = Layout::load_default();
        let mut seen = HashSet::new();
        for item in layout.command_items() {
            assert!(seen.insert(item.cmd.as_str()), "duplicate id {}", item.cmd);
        }
    }

    #[test]
    fn every_live_command_is_in_the_menus() {
        let layout = Layout::load_default();
        let live: HashSet<_> = layout
            .command_items()
            .iter()
            .filter_map(|c| Command::from_id(&c.cmd))
            .collect();
        for cmd in Command::ALL {
            assert!(live.contains(cmd), "{cmd:?} has no menu item");
        }
    }

    #[test]
    fn every_shortcut_parses() {
        let layout = Layout::load_default();
        for item in layout.command_items() {
            if let Some(s) = &item.shortcut {
                assert!(parse_shortcut(s).is_some(), "cannot parse {s} on {}", item.cmd);
            }
        }
    }

    #[test]
    fn shortcut_parsing() {
        let s = parse_shortcut("CmdOrCtrl+Shift+S").unwrap();
        assert_eq!(s.logical_key, egui::Key::S);
        assert!(s.modifiers.command && s.modifiers.shift);
        assert_eq!(parse_shortcut("CmdOrCtrl+-").unwrap().logical_key, egui::Key::Minus);
        assert_eq!(parse_shortcut("CmdOrCtrl+=").unwrap().logical_key, egui::Key::Equals);
        assert_eq!(parse_shortcut("Shift+F4").unwrap().logical_key, egui::Key::F4);
        assert_eq!(parse_shortcut("PageDown").unwrap().logical_key, egui::Key::PageDown);
    }
}

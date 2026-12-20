use std::{fmt::Debug, sync::Arc};

use deltos::theme::Theme;
use derive_more::{Deref, DerefMut};
use gearbox::{anyhow, glam::{Vec2, Vec4}, ui::{SDFFont, UiBundle}};
use getset::{CopyGetters, Getters};
use uuid::Uuid;

/// Implemented by anything that can be drawn as a single tile (node) in a node graph.  Returned
/// by `NodeGraphEditor::tiles` and drawn by `NodeGraphFileEditor`.
pub trait NodeGraphTile: Debug + Send {
    /// Unique ID of this tile.
    fn tile_id(&self) -> Uuid;

    /// Text shown in the tile's title bar.
    fn title(&self) -> String;

    /// Background color of the tile's title bar.
    fn color(&self, theme: &Theme) -> Vec4;

    /// The position of this tile, is the reposibility for each
    /// `NodeGraphTile` implementation to track position.
    fn position(&self) -> Vec2;

    /// Set the position of this tile.
    fn set_position(&mut self, position: Vec2);

    /// Connect an output button on this tile to another tiles input button.  Buttons are
    /// identified by `IOButton::id`.
    ///
    /// This may be cancelled to prevent any kind of illegal connections.
    fn connect(
        &mut self,
        output_button_id: Uuid,
        input_tile_id: Uuid,
        input_button_id: Uuid
    ) -> anyhow::Result<()>;

    /// Disconnect an output button on this tile from another tiles input button.  Buttons are
    /// identified by `IOButton::id`.
    fn disconnect(
        &mut self,
        output_button_id: Uuid,
        input_tile_id: Uuid,
        input_button_id: Uuid
    ) -> anyhow::Result<()>;

    /// Inputs shown on the left side of the tile.
    fn inputs(&self, theme: &Theme) -> Vec<IOButton>;

    /// Outputs shown on the right side of the tile.
    fn outputs(&self, theme: &Theme) -> Vec<(IOButton, Wires)>;

    /// Extra components shown under the tile's inputs and outputs, or `None` for none, the
    /// default.  Build editable parameters with `editor::property_field`, whose submitted text
    /// is passed to `set_property`.  The whole tile is rebuilt, calling this again, after each
    /// `set_property`.
    fn body(&self, theme: &Theme, font: &Arc<SDFFont>) -> Option<UiBundle> {
        let _ = (theme, font);
        None
    }

    /// Sets the property named `name` from the text typed into its `editor::property_field`.
    /// Called when the field is submitted with Enter or by clicking elsewhere, after which the
    /// tile is rebuilt from `body`, so a refused value goes back to the last good one.
    ///
    /// # Errors
    /// * The tile has no property named `name`, the default.
    /// * `value` isn't a valid value for the property.
    fn set_property(&mut self, name: &str, value: &str) -> anyhow::Result<()> {
        let _ = value;
        anyhow::bail!("{} has no property {name}", self.title())
    }

    /// Replaces the anchors of the wire from the output `output_button_id` to the input
    /// `input_button_id` on `input_tile_id`.  Anchors are points the wire bends through, in the
    /// same logical pixels as tile positions, ordered from the output to the input.  A tile that
    /// keeps them gives them back on the `Wire`s from `outputs`.  Called after a wire drawn
    /// through anchors is connected, or when a wire is drawn again through new anchors.
    ///
    /// # Errors
    /// * The tile doesn't keep anchors, the default, so its wires stay unbent.
    /// * There's no such wire.
    fn set_anchors(
        &mut self,
        output_button_id: Uuid,
        input_tile_id: Uuid,
        input_button_id: Uuid,
        anchors: Vec<Vec2>
    ) -> anyhow::Result<()> {
        let _ = (output_button_id, input_tile_id, input_button_id, anchors);
        anyhow::bail!("{} doesn't keep wire anchors", self.title())
    }
}

/// An input or output connection point on a tile.
///
/// Fields:
/// * id: Identifies the connection point to wires, `connect` and `disconnect`.  It must stay the
///   same every time the tile lists its inputs or outputs.
/// * name: Label shown next to the connection point.
/// * color: Color of the connection point.
/// * wire_rules: How many wires the connection point can have.
#[derive(Clone, Debug, Getters, CopyGetters)]
pub struct IOButton {
    #[getset(get_copy = "pub")]
    id: Uuid,
    #[getset(get = "pub")]
    name: String,
    #[getset(get_copy = "pub")]
    color: Vec4,
    #[getset(get_copy = "pub")]
    wire_rules: WireRules
}

impl IOButton {
    /// Creates an input or output connection point.
    ///
    /// # Parameters
    /// * id: Identifies the connection point, the same every time the tile lists it.
    /// * name: Label shown next to the connection point.
    /// * color: Color of the connection point.
    /// * wire_rules: How many wires the connection point can have.
    pub fn new(id: Uuid, name: impl Into<String>, color: Vec4, wire_rules: WireRules) -> Self {
        Self { id, name: name.into(), color, wire_rules }
    }
}

/// Defines if a wire node can take multiple wires in or out.
///
/// Variants
/// * Single: Single input or output wire
/// * Multi: Any amount of input or output wires
/// * Capped: Any amount of input or output wires capped at some amount
#[derive(Clone, Copy, Debug)]
pub enum WireRules { Single, Multi, Capped(usize) }

/// A single wire from an output to an input on another tile.  Two wires are equal when they end
/// at the same input, whatever their anchors, since an output has at most one wire to an input.
///
/// Fields:
/// * target_tile: ID of the tile the wire ends on.
/// * target_input: ID of the input on `target_tile` the wire ends at.
/// * anchors: Points the wire bends through on its way, in the same logical pixels as tile
///   positions, ordered from the output to the input.
#[derive(CopyGetters, Getters, Clone, Debug)]
pub struct Wire {
    #[getset(get_copy = "pub")]
    target_tile: Uuid,
    #[getset(get_copy = "pub")]
    target_input: Uuid,
    #[getset(get = "pub")]
    anchors: Vec<Vec2>
}

impl Wire {
    /// Creates a straight wire to an input on another tile.
    ///
    /// # Parameters
    /// * target_tile: ID of the tile the wire ends on.
    /// * target_input: ID of the input on `target_tile` the wire ends at.
    pub fn new(target_tile: Uuid, target_input: Uuid) -> Self {
        Self { target_tile, target_input, anchors: Vec::new() }
    }

    /// Creates a wire to an input on another tile that bends through `anchors`, ordered from the
    /// output to the input.
    pub fn with_anchors(target_tile: Uuid, target_input: Uuid, anchors: Vec<Vec2>) -> Self {
        Self { target_tile, target_input, anchors }
    }

    /// Replaces the points the wire bends through, ordered from the output to the input.
    pub fn set_anchors(&mut self, anchors: Vec<Vec2>) {
        self.anchors = anchors;
    }
}

impl PartialEq for Wire {
    /// Wires are equal when they end at the same input, see `Wire`.
    fn eq(&self, other: &Self) -> bool {
        self.target_tile == other.target_tile && self.target_input == other.target_input
    }
}

impl Eq for Wire {}

/// The wires out of one output, each drawn as a line to its target input.
///
/// Fields:
/// * wires: The wires out of the output.
#[derive(Clone, Debug, Default, Deref, DerefMut)]
pub struct Wires {
    wires: Vec<Wire>
}

impl Wires {
    /// Creates the wires out of an output.
    ///
    /// # Parameters
    /// * wires: The wires out of the output.
    pub fn new(wires: Vec<Wire>) -> Self {
        Self { wires }
    }
}

use bevy_ecs::{
    component::Component,
    entity::Entity,
    event::EntityEvent,
    hierarchy::ChildOf,
    observer::On,
    query::With,
    system::{Commands, Query},
};
use bevy_picking::{events::PointerClick, pointer::PointerButton};
use bevy_platform::collections::HashSet;

/// Implements logic for handling user focus over floating anchored ui hierarchies
pub struct FloatingUiFocusPlugin;

impl bevy_app::Plugin for FloatingUiFocusPlugin {
    fn build(&self, app: &mut bevy_app::App) {
        app.add_observer(update_should_close);
        app.add_observer(update_should_close_on_interaction);
        app.add_observer(should_close_current_tree_observer);
    }
}

/// If contents of entity are interacted with, focus should be kept
/// for given focus parent entity and its parents recursively
///
/// Component should be attached to root entity
#[derive(Component)]
pub struct FocusParent(pub Entity);

/// Add component to Ui tree root entity
///
/// This component will track if UI should be closed
/// in situations where something else is pressed on screen.
///
/// [`FocusShouldClose`]  will be inserted if UI should close.
#[derive(Component, Default, Clone, Copy)]
pub struct FocusDetectShouldClose {
    /// Bitmask of [`PointerButton`]s that must not insert [`FocusShouldClose`].
    ignore_buttons: u8,
}

impl FocusDetectShouldClose {
    const IGNORE_PRIMARY: u8 = 1 << 0;
    const IGNORE_SECONDARY: u8 = 1 << 1;
    const IGNORE_MIDDLE: u8 = 1 << 2;

    const fn button_bit(button: PointerButton) -> u8 {
        match button {
            PointerButton::Primary => Self::IGNORE_PRIMARY,
            PointerButton::Secondary => Self::IGNORE_SECONDARY,
            PointerButton::Middle => Self::IGNORE_MIDDLE,
        }
    }

    /// Chainable builder: mark `button` as ignored for focus-close.
    #[must_use]
    pub const fn with_ignores(mut self, button: PointerButton) -> Self {
        self.ignore_buttons |= Self::button_bit(button);
        self
    }

    /// Whether this detector ignores outside clicks from `button`.
    #[must_use]
    pub const fn ignores(self, button: PointerButton) -> bool {
        self.ignore_buttons & Self::button_bit(button) != 0
    }
}

/// Informs that something else was focused and view should close
#[derive(Component)]
pub struct FocusShouldClose;

/// Entity event signalizes that current floating anchored ui entity tree
/// hierarchy marked with [`FocusDetectShouldClose`] should be closed
#[derive(EntityEvent)]
pub struct FocusCloseCurrentTree {
    /// Source entity
    #[entity_event]
    pub entity: Entity,
}

impl FocusCloseCurrentTree {
    /// Create entity event for entity which will cause
    /// focus close detection to trigger for all ancestor elements
    pub fn new(entity: Entity) -> Self {
        Self { entity }
    }
}

/// Entity event signalizes that entity was interacted with without a pointer click (e.g. keyboard shortcut).
///
/// Closes unrelated focus trees like a primary click on it would.
#[derive(EntityEvent)]
pub struct FocusInteracted {
    /// Interacted entity
    #[entity_event]
    pub entity: Entity,
}

impl FocusInteracted {
    /// Create entity event for interacted entity
    pub fn new(entity: Entity) -> Self {
        Self { entity }
    }
}

fn should_close_current_tree_observer(
    event: On<FocusCloseCurrentTree>,
    should_close: Query<(), With<FocusDetectShouldClose>>,
    focus_parents: Query<&FocusParent>,
    child_of: Query<&ChildOf>,
    mut commands: Commands,
) {
    let mut current_entity = Some(event.entity);

    while let Some(entity) = current_entity.take() {
        let root_entity = child_of.root_ancestor(entity);

        if should_close.contains(root_entity) {
            commands.entity(root_entity).insert(FocusShouldClose);
        }

        if let Ok(focus_parent) = focus_parents.get(root_entity) {
            current_entity = Some(focus_parent.0);
        }
    }
}

fn update_should_close(
    pointer: On<PointerClick>,
    should_close: Query<(Entity, &FocusDetectShouldClose)>,
    focus_parents: Query<&FocusParent>,
    child_of: Query<&ChildOf>,
    mut commands: Commands,
) {
    if pointer.original_event_target() != pointer.entity {
        return;
    }
    close_unrelated(
        pointer.entity,
        pointer.button,
        &should_close,
        &focus_parents,
        &child_of,
        &mut commands,
    );
}

fn update_should_close_on_interaction(
    interaction: On<FocusInteracted>,
    should_close: Query<(Entity, &FocusDetectShouldClose)>,
    focus_parents: Query<&FocusParent>,
    child_of: Query<&ChildOf>,
    mut commands: Commands,
) {
    // Keyboard activation stands in for a primary click
    close_unrelated(
        interaction.entity,
        PointerButton::Primary,
        &should_close,
        &focus_parents,
        &child_of,
        &mut commands,
    );
}

/// Inserts [`FocusShouldClose`] on every focus tree not containing `entity`
/// (following [`FocusParent`] links), unless that tree ignores `button`
fn close_unrelated(
    entity: Entity,
    button: PointerButton,
    should_close: &Query<(Entity, &FocusDetectShouldClose)>,
    focus_parents: &Query<&FocusParent>,
    child_of: &Query<&ChildOf>,
    commands: &mut Commands,
) {
    // No elements to close
    if should_close.is_empty() {
        return;
    }

    let mut keep_open = HashSet::new();

    let mut current_entity = Some(entity);
    while let Some(entity) = current_entity.take() {
        let root_entity = child_of.root_ancestor(entity);

        if should_close.contains(root_entity) {
            keep_open.insert(root_entity);
        }

        if let Ok(focus_parent) = focus_parents.get(root_entity) {
            current_entity = Some(focus_parent.0);
        }
    }

    for (entity, detect) in should_close.iter() {
        if keep_open.contains(&entity) {
            continue;
        }
        if detect.ignores(button) {
            continue;
        }
        commands.entity(entity).insert(FocusShouldClose);
    }
}

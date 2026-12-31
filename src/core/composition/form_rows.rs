//! Sealed installation of one real caption and one body, without another owner.

use super::*;
use crate::widgets::form_row::{FormCaption, FormRow};

/// A guarded leading-caption recipe whose output is exactly its body's output.
pub struct FormRowRecipe<R: Mount> {
    caption: FormCaption,
    body:    R,
    layout:  FormRow,
    params:  Option<FlexParams>,
    z_order: i16,
    aligned: bool,
}

/// Compose one ordinary passive Label and one real separately mounted body.
///
/// The caption is validated before installation. Use FormCaption::new for a fallible
/// declaration and share its style with FormCaptionReserve when reserving columns.
/// Explicit alignment membership belongs to this root, or to its retained slot.
///
pub fn form_row<R: Mount>(caption: FormCaption, body: R) -> FormRowRecipe<R> {
    FormRowRecipe {
        caption,
        body,
        layout: FormRow::new(),
        params: None,
        z_order: 0,
        aligned: false,
    }
}

impl<R: Mount> FormRowRecipe<R> {
    /// Use checked row metrics without changing the body's declarations.
    pub fn with_layout(mut self, layout: FormRow) -> Self {
        self.layout = layout;
        self
    }

    /// Mark only this direct row as a participant in its containing local group.
    pub fn with_alignment_member(mut self, member: bool) -> Self {
        self.aligned = member;
        self
    }

    /// Apply ordinary flex placement only to the actual row root.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }

    /// Apply ordinary sibling order only to the actual row root.
    pub fn with_z_order(mut self, z: i16) -> Self {
        self.z_order = z;
        self
    }
}

impl<R: Mount> Mount for FormRowRecipe<R> {
    type Output = R::Output;
}

impl<R: Mount> private::Sealed for FormRowRecipe<R> {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let root = private::insert(&mut cx, self.layout, self.params, self.z_order);
        cx.tree.set_control_alignment_member(root, self.aligned);

        // Child installation failures retire only this candidate row.
        let caption = widget(self.caption.into_label()).install(private::Install::ordinary(cx.tree, root));
        if let Err(error) = caption {
            cx.tree.remove_node(root);
            return Err(error);
        }

        match self.body.install(private::Install::ordinary(cx.tree, root)) {
            Ok(body) => Ok(private::Installed {
                node:   root,
                output: body.output,
            }),
            Err(error) => {
                cx.tree.remove_node(root);
                Err(error)
            }
        }
    }
}

//! Review an editable quantity and reserve it once.
//! Run with `cargo run --locked --example shipment_review`.

use halcyon::{
    core::composition::{build, flex, widget},
    model::form_binder::{FormBinder, ValueSlot},
    prelude::*,
    widgets::readout::LabelValueReadout,
};
use std::num::NonZeroU32;

fn main() {
    App::new(AppConfig::new("Halcyon - Shipment review").with_size(540.0, 360.0)).run(ShipmentScreen::new(8));
}

struct Inventory {
    available: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Receipt {
    reserved:  NonZeroU32,
    remaining: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shortage {
    available: u32,
}

impl Inventory {
    fn reserve(&mut self, units: NonZeroU32) -> Result<Receipt, Shortage> {
        let remaining = self.available.checked_sub(units.get()).ok_or(Shortage { available: self.available })?;
        self.available = remaining;

        Ok(Receipt { reserved: units, remaining })
    }
}

#[derive(Clone, Copy)]
enum Command {
    Back,
    Review,
    Reserve,
}

#[derive(Clone, Copy, Default)]
enum Step {
    #[default]
    Quantity,
    Invalid,
    ReviewFirst,
    Confirm(NonZeroU32),
    Refused(Shortage),
    Reserved(Receipt),
}

#[derive(Default)]
struct Review {
    draft: String,
    step:  Step,
}

impl Review {
    fn edit(&mut self, draft: String) {
        self.draft = draft;
        self.step = Step::Quantity;
    }

    fn apply(&mut self, command: Command, stock: &mut Inventory) {
        self.step = match (self.step, command) {
            (_, Command::Back) => Step::Quantity,
            (Step::Reserved(receipt), _) => Step::Reserved(receipt),
            (_, Command::Review) => match self.draft.trim().parse::<NonZeroU32>() {
                Ok(units) => Step::Confirm(units),
                Err(_) => Step::Invalid,
            },
            (Step::Confirm(units), Command::Reserve) => match stock.reserve(units) {
                Ok(receipt) => Step::Reserved(receipt),
                Err(error) => Step::Refused(error),
            },
            (Step::Invalid | Step::Refused(_), Command::Reserve) => self.step,
            (_, Command::Reserve) => Step::ReviewFirst,
        };
    }

    fn caption(&self) -> String {
        match self.step {
            Step::Quantity => "Enter a quantity and choose Review.".into(),
            Step::Invalid => "Enter a whole number from 1 to 4294967295.".into(),
            Step::ReviewFirst => "Review the current quantity before reserving.".into(),
            Step::Confirm(units) => format!("Quantity {units}. Choose Reserve or go Back."),
            Step::Refused(error) => format!("Only {} available. Edit the quantity and review again.", error.available),
            Step::Reserved(receipt) => format!("Reserved {}. {} left. Back starts a new request.", receipt.reserved, receipt.remaining),
        }
    }
}

struct Form {
    binder:    FormBinder,
    quantity:  ValueSlot<String>,
    status:    WidgetHandle<Label>,
    available: WidgetHandle<LabelValueReadout>,
}

impl Form {
    fn mount(cx: &mut ScreenFrameContext<'_>, review: &Review, stock: &Inventory, commands: LocalCommandEmitter<Command>) -> Self {
        let binder = FormBinder::new();
        let quantity = binder.slot();
        let writer = quantity.writer();
        let mut field = TextField::new().with_text(&review.draft).with_placeholder("Quantity");
        field.set_on_change(move |text| writer.set(text.to_owned()));

        let (status, available) = cx
            .mount(flex(
                Flex::column().with_spacing(12.0).with_padding(EdgeInsets::all(20.0)),
                build(|scope| {
                    scope.mount(widget(Label::new("Shipment review")))?;
                    let available = scope.mount(widget(LabelValueReadout::new("Available", stock.available.to_string())).capture())?;
                    scope.mount(widget(Label::new("Quantity to reserve")))?;
                    scope.mount(widget(field))?;
                    scope.mount(flex(
                        Flex::row().with_spacing(8.0).with_wrap(),
                        build(|row| {
                            for (title, command) in [("Back", Command::Back), ("Review", Command::Review), ("Reserve", Command::Reserve)] {
                                row.mount(widget(Button::with_text(title).on_click(commands.callback(command))))?;
                            }
                            Ok(())
                        }),
                    ))?;
                    let status = scope.mount(widget(Label::new(review.caption())).capture())?;

                    Ok((status, available))
                }),
            ))
            .expect("shipment form construction");

        Self {
            binder,
            quantity,
            status,
            available,
        }
    }

    fn take_edit(&mut self, cx: &ScreenContext<'_>) -> Option<String> {
        let mut edit = None;
        self.binder
            .bind(cx, |values| edit = values.take(&self.quantity).expect("quantity belongs to the mounted form"));

        edit
    }

    fn project(&self, review: &Review, stock: &Inventory, cx: &mut ScreenContext<'_>) -> LocalCommandProjection {
        LocalCommandProjection::checked(
            cx,
            |tree| {
                tree.set_readout_value(&self.available, stock.available.to_string())?;
                tree.set_label_text(&self.status, review.caption())
            },
            |error| eprintln!("Shipment view unavailable: {error}"),
        )
    }
}

pub(crate) struct ShipmentScreen {
    stock:    Inventory,
    review:   Review,
    commands: LocalCommands<Command>,
    form:     Option<Form>,
}

impl ShipmentScreen {
    pub(crate) fn new(available: u32) -> Self {
        Self {
            stock:    Inventory { available },
            review:   Review::default(),
            commands: LocalCommands::new(),
            form:     None,
        }
    }
}

impl Screen for ShipmentScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let commands = cx.bind_local_commands(&mut self.commands).expect("shipment review owner");
        self.form = Some(Form::mount(cx, &self.review, &self.stock, commands));
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let Some(form) = &mut self.form else {
            return;
        };

        let mut show_edit = false;
        if let Some(text) = form.take_edit(cx)
            && text != self.review.draft
        {
            self.review.edit(text);
            show_edit = true;
        }

        let result = self.commands.settle(cx, |work, cx| {
            if let LocalCommandWork::Command(command) = work {
                self.review.apply(command, &mut self.stock);
            }

            // Recovery starts here. Neither write can reserve stock.
            show_edit = false;
            form.project(&self.review, &self.stock, cx)
        });

        match result {
            Ok(done) => {
                if done.report.has_failures() {
                    eprintln!("Shipment input failed: {:?}", done.report);
                }

                if matches!(done.state, LocalCommandSettlementState::ProjectionRefused | LocalCommandSettlementState::Retired) {
                    return;
                }
            }
            Err(LocalCommandSettleError::Suspended) => return,
            Err(error) => {
                eprintln!("Shipment input unavailable: {error}");
                return;
            }
        }

        // An edit can invalidate a review even when no button was pressed.
        if show_edit && form.project(&self.review, &self.stock, cx) == LocalCommandProjection::Refused {
            eprintln!("The changed draft could not be displayed");
        }
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stock_can_be_reserved_without_a_window() {
        let mut stock = Inventory { available: 8 };
        assert_eq!(stock.reserve(NonZeroU32::new(12).unwrap()), Err(Shortage { available: 8 }));
        assert_eq!(stock.available, 8);

        let all = NonZeroU32::new(8).unwrap();
        assert_eq!(stock.reserve(all), Ok(Receipt { reserved: all, remaining: 0 }));
        assert_eq!(stock.available, 0);
        assert_eq!(stock.reserve(all), Err(Shortage { available: 0 }));
    }

    #[test]
    fn invalid_and_revised_drafts_require_review() {
        let mut stock = Inventory { available: 8 };
        let mut review = Review::default();
        for draft in ["", "0", "-2", "1.5", "4294967296"] {
            review.edit(draft.into());
            review.apply(Command::Review, &mut stock);
            review.apply(Command::Reserve, &mut stock);
            assert!(matches!(review.step, Step::Invalid));
            assert_eq!(stock.available, 8);
        }

        review.edit("2".into());
        review.apply(Command::Review, &mut stock);
        review.edit("3".into());
        review.apply(Command::Reserve, &mut stock);
        assert!(matches!(review.step, Step::ReviewFirst));
        assert_eq!(stock.available, 8);

        review.apply(Command::Review, &mut stock);
        review.apply(Command::Back, &mut stock);
        assert_eq!(review.draft, "3");
        review.apply(Command::Reserve, &mut stock);
        assert_eq!(stock.available, 8);
    }

    #[test]
    fn a_receipt_survives_repeat_activation_and_back_never_refunds_it() {
        let mut stock = Inventory { available: 8 };
        let mut review = Review::default();
        review.edit(" 3 ".into());
        review.apply(Command::Review, &mut stock);
        review.apply(Command::Reserve, &mut stock);
        let receipt = review.caption();
        assert_eq!(receipt, "Reserved 3. 5 left. Back starts a new request.");

        for command in [Command::Reserve, Command::Review, Command::Reserve] {
            review.apply(command, &mut stock);
            assert_eq!(review.caption(), receipt);
            assert_eq!(stock.available, 5);
        }

        review.apply(Command::Back, &mut stock);
        assert_eq!(stock.available, 5);
        review.edit("6".into());
        review.apply(Command::Review, &mut stock);
        review.apply(Command::Reserve, &mut stock);
        assert_eq!(review.caption(), "Only 5 available. Edit the quantity and review again.");
        assert_eq!(stock.available, 5);
    }
}

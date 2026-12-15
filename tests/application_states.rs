use app::models::ApplicationState::{self, Approved, Dismissed, Draft, Rejected, Submitted, UnderReview};

#[test]
fn an_application_only_goes_through_the_valid_transitions() {
    let states: [ApplicationState; 6] = [Draft, Submitted, UnderReview, Approved, Rejected, Dismissed];
    let valid = [
        (Draft, Submitted),
        (Submitted, UnderReview),
        (UnderReview, Approved),
        (UnderReview, Rejected),
        (UnderReview, Dismissed),
        (UnderReview, Submitted),
        (Approved, UnderReview),
        (Rejected, UnderReview),
        (Dismissed, UnderReview),
    ];

    for from in states {
        for to in states {
            assert_eq!(from.can_become(to), valid.contains(&(from, to)), "{from:?} -> {to:?}");
        }
    }
}

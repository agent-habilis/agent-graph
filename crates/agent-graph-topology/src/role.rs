//! What an agent does in its graph.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    /// Any role that is not one of the others.
    Default,
    Leader,
    Worker,
    Advisor,
    Researcher,
    Architect,
    Reviewer,
    Tester,
    Security,
    Writer,
    Operator,
}

impl Role {
    pub(crate) const ALL: [Self; 11] = [
        Self::Default,
        Self::Leader,
        Self::Worker,
        Self::Advisor,
        Self::Researcher,
        Self::Architect,
        Self::Reviewer,
        Self::Tester,
        Self::Security,
        Self::Writer,
        Self::Operator,
    ];

    /// The icon and the name, as a statusline shows them. The icons need a Nerd Font.
    /// The leader, the worker, and the advisor have the icons of the default graphs.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Default => "\u{f05b5} default",
            Self::Leader => "\u{f04aa} leader",
            Self::Worker => "\u{f1322} worker",
            Self::Advisor => "\u{f0335} advisor",
            Self::Researcher => "\u{f0349} researcher",
            Self::Architect => "\u{f01de} architect",
            Self::Reviewer => "\u{f0d04} reviewer",
            Self::Tester => "\u{f0668} tester",
            Self::Security => "\u{f099d} security",
            Self::Writer => "\u{f06d3} writer",
            Self::Operator => "\u{f048b} operator",
        }
    }
}

/// One agent of a graph.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Agent {
    pub(crate) name: String,
    pub(crate) role: Role,
}

#[cfg(test)]
mod tests {
    use visage_tui::tui::width::string_width;

    use super::Role;
    use crate::tree::NODE_WIDTH;

    #[test]
    fn each_label_fits_in_a_node_after_an_icon_of_one_cell() {
        for role in Role::ALL {
            let label = role.label();
            assert!(
                string_width(label) <= usize::from(NODE_WIDTH) - 2,
                "{label}"
            );
            let (icon, _) = label.split_once(' ').expect("an icon and a name");
            assert_eq!(
                (string_width(icon), icon.chars().count()),
                (1, 1),
                "{label}"
            );
        }
    }
}

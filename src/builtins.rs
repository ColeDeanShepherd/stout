/// The names every program can use without defining them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Builtin {
    StdIn,
    StdOut,
    ReadLine,
    WriteLine,
    Ok,
    Error,
    ParseInt,
    RandomInt,
    Append,
    Get,
    Remove,
    Length,
    ReadLines,
    WriteLines,
    Text,
    Column,
    Button,
    TextEntry,
}

impl Builtin {
    pub(crate) const ALL: [Builtin; 18] = [
        Builtin::StdIn,
        Builtin::StdOut,
        Builtin::ReadLine,
        Builtin::WriteLine,
        Builtin::Ok,
        Builtin::Error,
        Builtin::ParseInt,
        Builtin::RandomInt,
        Builtin::Append,
        Builtin::Get,
        Builtin::Remove,
        Builtin::Length,
        Builtin::ReadLines,
        Builtin::WriteLines,
        Builtin::Text,
        Builtin::Column,
        Builtin::Button,
        Builtin::TextEntry,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Builtin::StdIn => "std_in",
            Builtin::StdOut => "std_out",
            Builtin::ReadLine => "read_line",
            Builtin::WriteLine => "write_line",
            Builtin::Ok => "ok",
            Builtin::Error => "error",
            Builtin::ParseInt => "parse_int",
            Builtin::RandomInt => "random_int",
            Builtin::Append => "append",
            Builtin::Get => "get",
            Builtin::Remove => "remove",
            Builtin::Length => "length",
            Builtin::ReadLines => "read_lines",
            Builtin::WriteLines => "write_lines",
            Builtin::Text => "text",
            Builtin::Column => "column",
            Builtin::Button => "button",
            Builtin::TextEntry => "text_entry",
        }
    }
}

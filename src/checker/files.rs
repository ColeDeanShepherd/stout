//! Types the file built-ins.

use super::types::Type;
use super::Checker;
use crate::ast::Effect;
use crate::builtins::Builtin;

impl<'a> Checker<'a> {
    pub(super) fn file_call(
        builtin: Builtin,
        args: &[Type<'a>],
        allowed: &[Effect],
    ) -> Result<Type<'a>, String> {
        let result = |success| Type::Result(Box::new(success));
        match (builtin, args) {
            (Builtin::ReadLines, [Type::String | Type::Never]) => {
                Self::require(Effect::ReadFile, allowed)?;
                let lines = Type::List { element: Box::new(Type::String), mutable: true };
                Ok(result(Type::Option(Box::new(lines))))
            }
            (Builtin::ReadLines, _) => Err("read_lines expects a path string".to_owned()),
            (Builtin::WriteLines, [Type::String | Type::Never, lines])
                if matches!(lines, Type::Never)
                    || matches!(lines, Type::List { element, .. } if element.fits(&Type::String)) =>
            {
                Self::require(Effect::WriteFile, allowed)?;
                Ok(result(Type::Nothing))
            }
            _ => Err("write_lines expects a path string and a list of strings".to_owned()),
        }
    }
}

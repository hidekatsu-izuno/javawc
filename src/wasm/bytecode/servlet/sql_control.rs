//! JDBC operations shared by compiled SQL tags. Cleanup must not replace
//! the original SQL failure.
use super::{Class, sql_source::INTERFACES};
use crate::wasm::bytecode::{
    concat::word,
    documents::virtual_call,
    exceptions::{self, Builtin, PAYLOAD},
    link::Linker,
    sql,
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

#[derive(Clone, Copy)]
pub(super) enum Method {
    Open(bool),
    Begin,
    Commit,
    Restore(bool),
    Close,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let db = Builtin::by_name("java/sql/Connection").expect("JDBC Connection");
        let mut locals = vec![];
        exceptions::open_catch(c);
        let (cause, tag, message) = match self {
            Self::Open(transaction) => {
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        INTERFACES[0],
                        "getConnection",
                        "()Ljava/sql/Connection;",
                        l,
                    )?),
                    W::Return,
                ]);
                (
                    1,
                    if transaction {
                        Class::JspTagException
                    } else {
                        Class::JspException
                    },
                    "Cannot acquire JDBC connection",
                )
            }
            Self::Begin => {
                // Return zero if no change was required, otherwise retain the
                // original isolation level for the matching restore operation.
                locals.push(ValType::I32);
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(db, "getTransactionIsolation", "()I", l)?),
                    W::LocalTee(2),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::Servlet(Class::JspTagException)),
                    W::Call(word("Transactions are not supported", l)),
                    c,
                );
                c.extend([
                    W::End,
                    W::LocalGet(1),
                    W::I32Eqz,
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::I32Eq,
                    W::I32Or,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::LocalSet(2),
                    W::Else,
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_call(db, "setTransactionIsolation", "(I)V", l)?),
                    W::End,
                    W::LocalGet(0),
                    W::I32Const(0),
                    W::Call(virtual_call(db, "setAutoCommit", "(Z)V", l)?),
                    W::LocalGet(2),
                    W::Return,
                ]);
                (3, Class::JspTagException, "Cannot start JDBC transaction")
            }
            Self::Commit => {
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(db, "commit", "()V", l)?),
                    W::Return,
                ]);
                (1, Class::JspTagException, "Cannot commit JDBC transaction")
            }
            Self::Restore(rollback) => {
                if rollback {
                    // A failed rollback must never be followed by an implicit
                    // commit through setAutoCommit(true).
                    c.extend([
                        W::LocalGet(0),
                        W::Call(virtual_call(db, "rollback", "()V", l)?),
                    ]);
                }
                c.extend([
                    W::LocalGet(1),
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_call(db, "setTransactionIsolation", "(I)V", l)?),
                    W::End,
                    W::LocalGet(0),
                    W::I32Const(1),
                    W::Call(virtual_call(db, "setAutoCommit", "(Z)V", l)?),
                    W::Return,
                ]);
                (2, Class::JspTagException, "")
            }
            Self::Close => {
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(db, "close", "()V", l)?),
                    W::Return,
                ]);
                (1, Class::JspTagException, "")
            }
        };
        exceptions::close_catch(c);
        locals.push(PAYLOAD);
        let standalone = matches!(self, Self::Open(false));
        let caught = if standalone {
            Builtin::Exception
        } else {
            Builtin::Sql(sql::Class::Exception)
        };
        c.extend([
            W::LocalTee(cause),
            W::RefTestNonNull(HeapType::Concrete(l.builtin_instance(caught))),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(cause),
            W::Throw(exceptions::TAG),
            W::End,
        ]);
        if standalone {
            // Query and update report a bad DataSource in the message only.
            // A transaction instead exposes its SQLException as the cause.
            let concat = virtual_call(
                Builtin::String,
                "concat",
                "(Ljava/lang/String;)Ljava/lang/String;",
                l,
            )?;
            exceptions::throw_new_with_detail(
                l.exception(Builtin::Servlet(tag)),
                [
                    W::Call(word("Unable to get connection, DataSource invalid: \"", l)),
                    W::LocalGet(cause),
                    W::Call(virtual_call(
                        Builtin::Throwable,
                        "toString",
                        "()Ljava/lang/String;",
                        l,
                    )?),
                    W::Call(concat),
                    W::Call(word("\"", l)),
                    W::Call(concat),
                ],
                c,
            );
        } else if !matches!(self, Self::Restore(_) | Self::Close) {
            c.extend(exceptions::new_throwable(
                l.exception(Builtin::Servlet(tag)),
                W::LocalGet(cause),
                W::Call(word(message, l)),
                true,
            ));
            c.push(W::Throw(exceptions::TAG));
        }
        Ok(locals)
    }
}

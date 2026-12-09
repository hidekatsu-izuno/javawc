use std::collections::HashSet;

use anyhow::Result;

use crate::java::classfile::{FINAL, MANDATED, PRIVATE, PUBLIC, STATIC, SYNTHETIC};

use super::{
    ClassEmitter,
    classfile::{Code, Member, Pool},
};

impl ClassEmitter<'_, '_> {
    pub(super) fn enum_members(
        &self,
        pool: &mut Pool,
        field_names: &HashSet<&str>,
        fields: &mut Vec<Member>,
        methods: &mut Vec<Member>,
    ) -> Result<String> {
        let mut storage = "$VALUES".to_owned();
        while field_names.contains(storage.as_str()) {
            storage.push('$');
        }
        let array = format!("[L{};", self.name);
        fields.push(Member {
            annotations: Default::default(),
            exceptions: Vec::new(),
            signature: None,
            access: PRIVATE | STATIC | FINAL | SYNTHETIC,
            name: storage.clone(),
            descriptor: array.clone(),
            body: None,
            parameters: Vec::new(),
        });

        let mut code = Code::default();
        let values = pool.member(9, &self.name, &storage, &array)?;
        let clone = pool.member(10, &array, "clone", "()Ljava/lang/Object;")?;
        let array_class = pool.class(&array)?;
        code.indexed(0xb2, values, 0, 1)?;
        code.indexed(0xb6, clone, 1, 1)?;
        code.indexed(0xc0, array_class, 1, 1)?;
        code.op(&[0xb0], 1, 0)?;
        methods.push(Member {
            annotations: Default::default(),
            exceptions: Vec::new(),
            signature: None,
            access: PUBLIC | STATIC,
            name: "values".into(),
            descriptor: format!("(){array}"),
            body: Some(code.body(0, Vec::new(), Vec::new())?),
            parameters: Vec::new(),
        });

        let mut code = Code::default();
        let owner = pool.class(&self.name)?;
        let value_of = pool.member(
            10,
            "java/lang/Enum",
            "valueOf",
            "(Ljava/lang/Class;Ljava/lang/String;)Ljava/lang/Enum;",
        )?;
        code.indexed(0x13, owner, 0, 1)?; // ldc_w enum Class
        code.op(&[0x2a], 0, 1)?; // aload_0, name argument
        code.indexed(0xb8, value_of, 2, 1)?;
        code.indexed(0xc0, owner, 1, 1)?;
        code.op(&[0xb0], 1, 0)?;
        methods.push(Member {
            annotations: Default::default(),
            exceptions: Vec::new(),
            signature: None,
            access: PUBLIC | STATIC,
            name: "valueOf".into(),
            descriptor: format!("(Ljava/lang/String;)L{};", self.name),
            body: Some(code.body(1, Vec::new(), Vec::new())?),
            parameters: vec![(Some("name".into()), MANDATED)],
        });
        Ok(storage)
    }
}

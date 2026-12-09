use std::{collections::HashMap, sync::LazyLock};

pub(super) struct Method {
    name: &'static str,
    descriptor: &'static str,
    pub signature: Option<&'static str>,
    pub exceptions: Vec<&'static str>,
}

pub(super) fn method(owner: &str, name: &str, descriptor: &str) -> Option<&'static Method> {
    if !owner.starts_with("jakarta/servlet/") {
        return None;
    }
    static METHODS: LazyLock<HashMap<&'static str, Vec<Method>>> = LazyLock::new(|| {
        let mut methods = HashMap::<_, Vec<_>>::new();
        for line in include_str!("../../../runtime_data/servlet-methods-6.1.tsv")
            .lines()
            .filter(|line| !line.starts_with('#'))
        {
            let mut fields = line.split('\t');
            let owner = fields.next().expect("Servlet method owner");
            let name = fields.next().expect("Servlet method name");
            let descriptor = fields.next().expect("Servlet method descriptor");
            let signature = fields.next().filter(|&value| value != "-");
            let exceptions = fields.next().expect("Servlet method exceptions");
            let exceptions = if exceptions == "-" {
                Vec::new()
            } else {
                exceptions.split(',').collect()
            };
            methods.entry(owner).or_default().push(Method {
                name,
                descriptor,
                signature,
                exceptions,
            });
        }
        methods
    });
    METHODS
        .get(owner)?
        .iter()
        .find(|method| method.name == name && method.descriptor == descriptor)
}

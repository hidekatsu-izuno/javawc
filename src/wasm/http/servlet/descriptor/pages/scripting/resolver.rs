//! Detect registrations that can affect JSP deferred expressions. Using EL in
//! a separate StandardELContext does not change the page's resolver chain.
use crate::java::{
    JavaVersion,
    classfile::ClassFile,
    compiler::{TokenKind, tokenize},
};

const REGISTER: &str = "addELResolver";

fn reflective_name(text: &[u16]) -> bool {
    text.len() == REGISTER.len() && text.iter().copied().eq(REGISTER.encode_utf16())
}

fn method_lookup(name: &str) -> bool {
    matches!(
        name,
        "getMethod" | "getDeclaredMethod" | "getMethods" | "getDeclaredMethods"
    )
}

fn context_type(descriptor: &str) -> bool {
    descriptor.contains("Ljakarta/servlet/jsp/JspApplicationContext;")
        || descriptor.contains("Ljavax/servlet/jsp/JspApplicationContext;")
}

pub(super) fn in_source(text: &[u16], release: JavaVersion) -> bool {
    // Java Unicode escapes are processed before comment and string recognition.
    let mut context = false;
    let mut reflection = false;
    for token in tokenize(text, release).tokens {
        match token.kind {
            TokenKind::Identifier(name) => {
                if matches!(name.as_str(), REGISTER | "CompositeELResolver") {
                    return true;
                }
                context |= matches!(
                    name.as_str(),
                    "JspApplicationContext" | "getJspApplicationContext"
                );
                reflection |= method_lookup(&name)
                    || matches!(name.as_str(), "findVirtual" | "invoke" | "unreflect");
            }
            TokenKind::String(value) | TokenKind::TextBlock(value) if reflective_name(&value) => {
                return true;
            }
            _ => {}
        }
    }
    context && reflection
}

pub(super) fn in_class(bytes: &[u8]) -> bool {
    // Only decode the small subset of classes with a candidate method or type.
    let mentions_context = memchr::memmem::find(bytes, b"JspApplicationContext").is_some();
    if !mentions_context && memchr::memmem::find(bytes, b"ELResolver").is_none() {
        return false;
    }
    let Ok((class, _)) = ClassFile::read_model(bytes) else {
        return true;
    };
    // A computed method name leaves no String constant. Check for a typed
    // JSP application context and reflective access in the same class.
    let mut context = false;
    let mut reflection = false;
    let direct = (1..class.pool_size()).any(|index| match class.pool_record(index) {
        // CONSTANT_String can name a method looked up through reflection.
        Some([8, name, _]) => class
            .pool_utf8(name as usize)
            .is_none_or(|text| reflective_name(&text)),
        // Method references include the targets of method handles and lambdas.
        Some([10 | 11, _, _]) => {
            let Ok((method, _)) = class.method_ref(index as u16) else {
                return true;
            };
            if mentions_context {
                context |= context_type(&method.descriptor);
                reflection |= match method.class.as_str() {
                    "java/lang/Class" => method_lookup(&method.name),
                    "java/lang/reflect/Method" => method.name == "invoke",
                    "java/lang/invoke/MethodHandles$Lookup" => {
                        matches!(method.name.as_str(), "findVirtual" | "unreflect")
                    }
                    _ => false,
                };
            }
            if !matches!(
                method.descriptor.as_str(),
                "(Ljakarta/el/ELResolver;)V" | "(Ljavax/el/ELResolver;)V"
            ) {
                return false;
            }
            match method.name.as_str() {
                REGISTER => !matches!(
                    method.class.as_str(),
                    "jakarta/el/StandardELContext"
                        | "javax/el/StandardELContext"
                        | "jakarta/el/ELManager"
                        | "javax/el/ELManager"
                ),
                // An application can also modify an exposed composite directly.
                "add" => true,
                _ => false,
            }
        }
        _ => false,
    });
    direct
        || reflection
            && (context
                || class.referenced_classes().any(|name| {
                    matches!(
                        name.as_str(),
                        "jakarta/servlet/jsp/JspApplicationContext"
                            | "javax/servlet/jsp/JspApplicationContext"
                    )
                })
                || class.methods.iter().any(|m| context_type(&m.descriptor))
                || class.fields.iter().any(|f| context_type(&f.descriptor)))
}

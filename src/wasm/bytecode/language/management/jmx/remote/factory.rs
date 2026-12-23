//! Client and server provider selection runs in the guest so the current thread's loader,
//! application classes, service descriptors and mutable properties are visible.
use super::*;
use crate::wasm::bytecode::{
    collections::{self, Class as Coll},
    exceptions::{PAYLOAD, TAG},
    link::NULL_REF,
    services,
};
pub(super) const CREATE: &str = "(Ljavax/management/remote/JMXServiceURL;Ljava/util/Map;)Ljavax/management/remote/JMXConnector;";
pub(super) const CREATE_SERVER: &str = "(Ljavax/management/remote/JMXServiceURL;Ljava/util/Map;Ljavax/management/MBeanServer;)Ljavax/management/remote/JMXConnectorServer;";

#[derive(Clone, Copy)]
struct Provider {
    api: Builtin,
    suffix: &'static str,
    method: &'static str,
    descriptor: &'static str,
}

impl Provider {
    fn invoke<R: Read + Seek>(self, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
        if self.api == builtin(ConnectorServerProvider) {
            c.push(W::LocalGet(MBEAN_SERVER));
        }
        c.push(W::Call(virtual_call(
            self.api,
            self.method,
            self.descriptor,
            l,
        )?));
        Ok(())
    }
}

const LOADER_KEY: &str = "jmx.remote.protocol.provider.class.loader";
const PACKAGES_KEY: &str = "jmx.remote.protocol.provider.pkgs";
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const MAP: Builtin = Builtin::Collections(Coll::Map);
const ITER: Builtin = Builtin::Collections(Coll::Iterator);
const SERVICE: Builtin = Builtin::Services(services::Class::Loader);
const NULL: W<'static> = W::RefNull(NULL_REF);

// Keep the same local indices for client and server discovery.
const URL: u32 = 0;
const INPUT: u32 = 1;
const MBEAN_SERVER: u32 = 2;
const ENV: u32 = 3;
const LOADER: u32 = 4;
const PROTOCOL: u32 = 5;
const PACKAGES: u32 = 6;
const CURSOR: u32 = 7;
const NAME: u32 = 8;
const PROVIDER: u32 = 9;
const ERROR: u32 = 10;
const FIRST: u32 = 11;
const TMP: u32 = 12;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    connect: bool,
    env: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if connect {
        c.extend([W::LocalGet(URL), W::RefIsNull]);
        reject(Builtin::NullPointerException, "Null JMXServiceURL", l, c);
        let result = if env { 2 } else { 1 };
        c.extend([
            W::LocalGet(URL),
            if env { W::LocalGet(INPUT) } else { NULL },
            W::Call(static_call(
                class,
                builtin(ConnectorFactory),
                "newJMXConnector",
                CREATE,
                l,
            )?),
            W::LocalTee(result),
            if env { W::LocalGet(INPUT) } else { NULL },
            W::Call(virtual_call(
                builtin(Connector),
                "connect",
                "(Ljava/util/Map;)V",
                l,
            )?),
            W::LocalGet(result),
        ]);
        return Ok(vec![PAYLOAD]);
    }
    let server = l.classes.builtin(class) == Some(builtin(ConnectorServerFactory));
    let provider = if server {
        Provider {
            api: builtin(ConnectorServerProvider),
            suffix: ".ServerProvider",
            method: "newJMXConnectorServer",
            descriptor: CREATE_SERVER,
        }
    } else {
        Provider {
            api: builtin(ConnectorProvider),
            suffix: ".ClientProvider",
            method: "newJMXConnector",
            descriptor: CREATE,
        }
    };
    environment(class, l, c)?;
    if l.classes.target_release() >= 15 {
        c.extend([W::LocalGet(URL), W::RefIsNull]);
        reject(
            Builtin::NullPointerException,
            r#"Cannot invoke "javax.management.remote.JMXServiceURL.getProtocol()" because "serviceURL" is null"#,
            l,
            c,
        );
    }
    c.extend([
        W::LocalGet(URL),
        W::Call(virtual_call(builtin(ServiceUrl), "getProtocol", STR, l)?),
        W::LocalSet(PROTOCOL),
    ]);
    configured(class, provider, l, c)?;
    discover(class, provider, l, c)?;
    // Explicit and service-loaded providers take priority. Constructing the
    // built-in connector neither exports a server nor opens a connection.
    use super::super::wire::Class::{RMIConnector, RMIConnectorServer};
    let (kind, descriptor) = if server {
        (
            RMIConnectorServer,
            "(Ljavax/management/remote/JMXServiceURL;Ljava/util/Map;Ljavax/management/MBeanServer;)V",
        )
    } else {
        (
            RMIConnector,
            "(Ljavax/management/remote/JMXServiceURL;Ljava/util/Map;)V",
        )
    };
    let (ty, init) = collections::constructor(class, builtin(Wire(kind)), descriptor, l)?;
    c.extend([
        W::LocalGet(PROTOCOL),
        W::Call(word("rmi", l)),
        W::Call(virtual_call(
            Builtin::String,
            "equals",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::If(BlockType::Empty),
        W::StructNewDefault(ty),
        W::LocalTee(TMP),
        W::LocalGet(URL),
        W::LocalGet(ENV),
    ]);
    if server {
        c.push(W::LocalGet(MBEAN_SERVER));
    }
    c.extend([W::Call(init), W::LocalGet(TMP), W::Return, W::End]);
    c.extend([
        W::Call(word("Unsupported protocol: ", l)),
        W::LocalGet(PROTOCOL),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(TMP),
    ]);
    c.extend(exceptions::new_throwable(
        l.exception(Builtin::MalformedURLException),
        W::LocalGet(FIRST),
        W::LocalGet(TMP),
        true,
    ));
    c.push(W::Throw(TAG));
    Ok(vec![PAYLOAD; (TMP - 1 - u32::from(server)) as usize])
}

fn environment<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let map = Builtin::Collections(Coll::HashMap);
    let (ty, empty) = collections::constructor(class, map, "()V", l)?;
    let copy = collections::constructor(class, map, "(Ljava/util/Map;)V", l)?.1;
    c.extend([
        W::LocalGet(INPUT),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(ty),
        W::LocalTee(ENV),
        W::Call(empty),
        W::Else,
    ]);
    check_keys(INPUT, CURSOR, TMP, l, c)?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(ENV),
        W::LocalGet(INPUT),
        W::Call(copy),
        W::End,
        W::LocalGet(ENV),
        W::Call(word(LOADER_KEY, l)),
        W::Call(virtual_call(MAP, "get", GET, l)?),
        W::LocalTee(LOADER),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(static_call(
            class,
            Builtin::Thread,
            "currentThread",
            "()Ljava/lang/Thread;",
            l,
        )?),
        W::Call(virtual_call(
            Builtin::Thread,
            "getContextClassLoader",
            "()Ljava/lang/ClassLoader;",
            l,
        )?),
        W::LocalSet(LOADER),
        W::Else,
        W::LocalGet(LOADER),
        W::RefTestNonNull(HeapType::Concrete(
            l.classes.load_builtin(Builtin::ClassLoader),
        )),
        W::I32Eqz,
    ]);
    reject(
        Builtin::IllegalArgumentException,
        "The ClassLoader supplied in the environment map using the jmx.remote.protocol.provider.class.loader attribute is not an instance of java.lang.ClassLoader",
        l,
        c,
    );
    c.push(W::End);
    Ok(())
}

pub(in crate::wasm::bytecode::language::management::jmx) fn check_keys<R: Read + Seek>(
    input: u32,
    cursor: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(input),
        W::Call(virtual_call(MAP, "keySet", "()Ljava/util/Set;", l)?),
        W::Call(virtual_call(
            Builtin::Collections(Coll::Set),
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        W::LocalSet(cursor),
    ]);
    begin_iteration(cursor, l, c)?;
    c.extend([
        W::LocalTee(tmp),
        W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(Builtin::String))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(word("Attributes contain key that is not a string: ", l)),
        W::LocalGet(tmp),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word("null", l)),
        W::Else,
        W::LocalGet(tmp),
        W::Call(l.object_to_string()?),
        W::End,
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(tmp),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        W::LocalGet(tmp),
        c,
    );
    c.extend([W::End, W::Br(0), W::End, W::End]);
    Ok(())
}

fn begin_iteration<R: Read + Seek>(
    cursor: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::Call(virtual_call(ITER, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(cursor),
        W::Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", l)?),
    ]);
    Ok(())
}

// The provider exception has a separate legacy cause field.
fn provider_error<R: Read + Seek>(
    class: u32,
    cause: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, init) = collections::constructor(
        class,
        builtin(ProviderException),
        "(Ljava/lang/String;Ljava/lang/Throwable;)V",
        l,
    )?;
    c.extend([
        W::LocalSet(TMP),
        W::StructNewDefault(ty),
        W::LocalTee(PROVIDER),
        W::LocalGet(TMP),
        if cause { W::LocalGet(ERROR) } else { NULL },
        W::Call(init),
        W::LocalGet(PROVIDER),
        W::Throw(TAG),
    ]);
    Ok(())
}

fn configured<R: Read + Seek>(
    class: u32,
    provider: Provider,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = Builtin::String;
    c.extend([
        W::LocalGet(ENV),
        W::Call(word(PACKAGES_KEY, l)),
        W::Call(virtual_call(MAP, "get", GET, l)?),
        W::LocalTee(PACKAGES),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(word(PACKAGES_KEY, l)),
        W::Call(static_call(
            class,
            Builtin::System,
            "getProperty",
            "(Ljava/lang/String;)Ljava/lang/String;",
            l,
        )?),
        W::LocalSet(PACKAGES),
        W::End,
        W::Block(BlockType::Empty),
        W::LocalGet(PACKAGES),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(PACKAGES),
        W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(string))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(word(
            "Value of jmx.remote.protocol.provider.pkgs parameter is not a String: ",
            l,
        )),
        W::LocalGet(PACKAGES),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::Call(virtual_call(Builtin::Class, "getName", STR, l)?),
        W::Call(l.concatenate_strings(2)),
    ]);
    provider_error(class, false, l, c)?;
    c.extend([
        W::End,
        W::LocalGet(PACKAGES),
        W::Call(virtual_call(string, "trim", STR, l)?),
        W::Call(virtual_call(string, "isEmpty", "()Z", l)?),
        W::BrIf(0),
    ]);
    for method in ["startsWith", "endsWith"] {
        c.extend([
            W::LocalGet(PACKAGES),
            W::Call(word("|", l)),
            W::Call(virtual_call(string, method, "(Ljava/lang/String;)Z", l)?),
        ]);
    }
    c.extend([
        W::I32Or,
        W::LocalGet(PACKAGES),
        W::Call(word("||", l)),
        W::Call(virtual_call(string, "indexOf", "(Ljava/lang/String;)I", l)?),
        W::I32Const(0),
        W::I32GeS,
        W::I32Or,
        W::If(BlockType::Empty),
        W::Call(word(
            "Value of jmx.remote.protocol.provider.pkgs contains an empty element: ",
            l,
        )),
        W::LocalGet(PACKAGES),
        W::Call(l.concatenate_strings(2)),
    ]);
    provider_error(class, false, l, c)?;
    let tokens = Builtin::Collections(Coll::StringTokenizer);
    let (ty, init) =
        collections::constructor(class, tokens, "(Ljava/lang/String;Ljava/lang/String;)V", l)?;
    let replace = virtual_call(string, "replace", "(CC)Ljava/lang/String;", l)?;
    c.extend([
        W::End,
        W::StructNewDefault(ty),
        W::LocalTee(CURSOR),
        W::LocalGet(PACKAGES),
        W::Call(word("|", l)),
        W::Call(init),
        W::Call(word(".", l)),
        W::LocalGet(PROTOCOL),
        W::I32Const(i32::from(b'+')),
        W::I32Const(i32::from(b'.')),
        W::Call(replace),
        W::I32Const(i32::from(b'-')),
        W::I32Const(i32::from(b'_')),
        W::Call(replace),
        W::Call(word(provider.suffix, l)),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(PACKAGES),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURSOR),
        W::Call(virtual_call(tokens, "hasMoreTokens", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(CURSOR),
        W::Call(virtual_call(tokens, "nextToken", STR, l)?),
        W::LocalGet(PACKAGES),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(NAME),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(NAME),
        W::I32Const(1),
        W::LocalGet(LOADER),
        W::Call(static_call(
            class,
            Builtin::Class,
            "forName",
            "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
            l,
        )?),
        W::LocalSet(PROVIDER),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        W::LocalTee(ERROR),
        W::RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::ClassNotFoundException),
        )),
        W::BrIf(1),
        W::LocalGet(ERROR),
        W::Throw(TAG),
        W::End,
    ]);
    let contract = l.classes.load_builtin(provider.api);
    c.extend([
        W::Call(l.class_mirror(contract).1),
        W::LocalGet(PROVIDER),
        W::Call(virtual_call(
            Builtin::Class,
            "isAssignableFrom",
            "(Ljava/lang/Class;)Z",
            l,
        )?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(word(
            &format!(
                "Provider class does not implement {}: ",
                provider.api.name().replace('/', ".")
            ),
            l,
        )),
        W::LocalGet(NAME),
        W::Call(l.concatenate_strings(2)),
    ]);
    provider_error(class, false, l, c)?;
    c.extend([W::End, W::Block(BlockType::Empty)]);
    // isAssignableFrom above proves the constructor receiver is a provider.
    // Unbounded Class.newInstance would retain unrelated SDK constructors.
    let (instantiate, _) = l.virtual_call_with_hints(
        class,
        &MethodRef {
            class: Builtin::Class.name().into(),
            name: "newInstance".into(),
            descriptor: "()Ljava/lang/Object;".into(),
        },
        false,
        Some(crate::wasm::bytecode::reflection::Hint::ClassBound(
            contract,
        )),
        [None; 3],
    )?;
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(PROVIDER),
        W::Call(instantiate),
        W::LocalSet(PROVIDER),
        W::Br(2),
    ]);
    catch_exception(l, c);
    c.extend([
        W::Call(word("Exception when instantiating provider [", l)),
        W::LocalGet(NAME),
        W::Call(word("]", l)),
        W::Call(l.concatenate_strings(3)),
    ]);
    provider_error(class, true, l, c)?;
    c.push(W::End);
    // A provider defined by a parent must be given a child delegating
    // to the requested loader, not direct access to that loader.
    let wrapper = l.builtin_instance(builtin(ProviderLoader));
    let loader = l.classes.load_builtin(Builtin::ClassLoader);
    let init = l
        .construct(
            wrapper,
            &MethodRef {
                class: Builtin::ClassLoader.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/lang/ClassLoader;)V".into(),
            },
            loader,
            wrapper,
        )?
        .context("JMX provider class loader constructor")?;
    c.extend([
        W::LocalGet(LOADER),
        W::RefIsNull,
        W::I32Eqz,
        W::LocalGet(PROVIDER),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::Call(virtual_call(
            Builtin::Class,
            "getClassLoader",
            "()Ljava/lang/ClassLoader;",
            l,
        )?),
        W::LocalGet(LOADER),
        W::RefEq,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::StructNewDefault(wrapper),
        W::LocalTee(TMP),
        W::LocalGet(LOADER),
        W::Call(init),
        W::LocalGet(TMP),
        W::LocalSet(LOADER),
        W::End,
        W::LocalGet(ENV),
        W::Call(word(LOADER_KEY, l)),
        W::LocalGet(LOADER),
        W::Call(virtual_call(
            MAP,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::Drop,
        W::LocalGet(PROVIDER),
        W::LocalGet(URL),
        W::LocalGet(ENV),
        W::Call(static_call(
            class,
            Builtin::Collections(Coll::Collections),
            "unmodifiableMap",
            "(Ljava/util/Map;)Ljava/util/Map;",
            l,
        )?),
    ]);
    provider.invoke(l, c)?;
    c.extend([W::Return, W::End, W::End]);
    Ok(())
}

fn catch_exception<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    exceptions::close_catch(c);
    c.extend([
        W::LocalTee(ERROR),
        W::RefTestNonNull(HeapType::Concrete(l.exception(Builtin::Exception))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(ERROR),
        W::Throw(TAG),
        W::End,
    ]);
}

fn discover<R: Read + Seek>(
    class: u32,
    provider: Provider,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let contract = l.classes.load_builtin(provider.api);
    c.extend([
        W::LocalGet(LOADER),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(l.class_mirror(contract).1),
        W::LocalGet(LOADER),
        W::Call(static_call(
            class,
            SERVICE,
            "load",
            "(Ljava/lang/Class;Ljava/lang/ClassLoader;)Ljava/util/ServiceLoader;",
            l,
        )?),
        W::Call(virtual_call(
            SERVICE,
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        W::LocalSet(CURSOR),
    ]);
    begin_iteration(CURSOR, l, c)?;
    c.push(W::LocalSet(PROVIDER));
    exceptions::open_catch(c);
    c.extend([W::LocalGet(PROVIDER), W::LocalGet(URL), W::LocalGet(ENV)]);
    provider.invoke(l, c)?;
    c.extend([W::LocalTee(TMP), W::RefIsNull]);
    if l.classes.target_release() == 8 {
        // Java 8 returns immediately from service discovery even on null,
        // losing any previous provider failure. Later versions keep looking.
        c.extend([
            W::If(BlockType::Empty),
            NULL,
            W::LocalSet(FIRST),
            W::Br(4),
            W::End,
        ]);
    } else {
        c.push(W::BrIf(2));
    }
    c.extend([W::LocalGet(TMP), W::Return]);
    catch_exception(l, c);
    // A malformed URL declines this provider. Preserve the first other
    // failure for the final unsupported-protocol exception if none succeed.
    c.extend([
        W::LocalGet(ERROR),
        W::RefTestNonNull(HeapType::Concrete(l.exception(builtin(ProviderException)))),
        W::If(BlockType::Empty),
        W::LocalGet(ERROR),
        W::Throw(TAG),
        W::End,
        W::LocalGet(ERROR),
        W::RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::MalformedURLException),
        )),
        W::BrIf(0),
        W::LocalGet(FIRST),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(ERROR),
        W::RefTestNonNull(HeapType::Concrete(l.exception(Builtin::IOException))),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(ERROR),
        W::Else,
        W::LocalGet(ERROR),
        W::Call(virtual_call(Builtin::Throwable, "getMessage", STR, l)?),
        W::LocalSet(TMP),
    ]);
    c.extend(exceptions::new_throwable(
        l.exception(Builtin::IOException),
        W::LocalGet(ERROR),
        W::LocalGet(TMP),
        true,
    ));
    c.extend([
        W::End,
        W::LocalSet(FIRST),
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    Ok(())
}

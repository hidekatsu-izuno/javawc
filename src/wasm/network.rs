//! Host services for OpenJDK networking.

use wasm_encoder::{
    ComponentBuilder, ComponentExportKind, ComponentTypeRef, ExportKind, InstanceType,
    PrimitiveValType,
};

pub(super) const MODULE: &str = "javawc:runtime/network";
const INTERFACE: &str = "javawc:runtime/network@0.1.0";
const HOSTNAME_INTERFACE: &str = "javawc:runtime/network@0.2.0";
const LOOKUP_INTERFACE: &str = "javawc:runtime/network@0.3.0";
const REACHABILITY_INTERFACE: &str = "javawc:runtime/network@0.4.0";
const INTERFACES_INTERFACE: &str = "javawc:runtime/network@0.5.0";
const INTERFACE_PROPERTIES: &str = "javawc:runtime/network@0.6.0";
const PORT_RANGE_INTERFACE: &str = "javawc:runtime/network@0.7.0";
const DNS_CONFIGURATION_INTERFACE: &str = "javawc:runtime/network@0.8.0";
const SYSTEM_PROXY_INTERFACE: &str = "javawc:runtime/network@0.9.0";
const DATAGRAM_INTERFACE: &str = "javawc:runtime/network@0.10.0";
const DATAGRAM_DISPATCH_INTERFACE: &str = "javawc:runtime/network@0.11.0";
const SELECTOR_INTERFACE: &str = "javawc:runtime/network@0.12.0";
const PIPE_INTERFACE: &str = "javawc:runtime/network@0.13.0";
const INHERITED_INTERFACE: &str = "javawc:runtime/network@0.14.0";
const TCP_INTERFACE: &str = "javawc:runtime/network@0.15.0";
const SOCKET_OPTIONS_INTERFACE: &str = "javawc:runtime/network@0.16.0";
const NATIVE_TCP_INTERFACE: &str = "javawc:runtime/network@0.17.0";
const MULTICAST_INTERFACE: &str = "javawc:runtime/network@0.18.0";
const UNIX_DOMAIN_INTERFACE: &str = "javawc:runtime/network@0.19.0";

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Interface {
    #[default]
    IpSupport,
    Hostname,
    Lookup,
    Reachability,
    Interfaces,
    Properties,
    PortRange,
    DnsConfiguration,
    SystemProxy,
    Datagram,
    DatagramDispatch,
    Selector,
    Pipe,
    Inherited,
    Tcp,
    SocketOptions,
    NativeTcp,
    Multicast,
    UnixDomain,
}

impl Interface {
    pub(super) const COUNT: usize = 19;

    pub(super) fn for_import(name: &str) -> Option<Self> {
        HOSTS
            .iter()
            .find(|host| host.name == name)
            .map(|host| host.interface)
    }
}

use PrimitiveValType::{Bool, S32, S64, U64};

struct Host {
    name: &'static str,
    params: &'static [(&'static str, PrimitiveValType)],
    result: Option<PrimitiveValType>,
    interface: Interface,
}

const HOSTS: &[Host] = &[
    Host {
        name: "supports-ip",
        params: &[("family", S32), ("prefer-ipv4", Bool)],
        result: Some(Bool),
        interface: Interface::IpSupport,
    },
    Host {
        name: "hostname-start",
        params: &[("compact", Bool)],
        result: Some(S32),
        interface: Interface::Hostname,
    },
    Host {
        name: "hostname-word",
        params: &[("offset", S32)],
        result: Some(U64),
        interface: Interface::Hostname,
    },
    Host {
        name: "lookup-start",
        params: &[("length", S32)],
        result: None,
        interface: Interface::Lookup,
    },
    Host {
        name: "lookup-input-word",
        params: &[("word", U64)],
        result: None,
        interface: Interface::Lookup,
    },
    Host {
        name: "lookup-resolve",
        params: &[("policy", S32)],
        result: Some(S32),
        interface: Interface::Lookup,
    },
    Host {
        name: "lookup-entry",
        params: &[("index", S32), ("part", S32)],
        result: Some(U64),
        interface: Interface::Lookup,
    },
    Host {
        name: "reverse-lookup",
        params: &[
            ("length", S32),
            ("low", U64),
            ("high", U64),
            ("compact", Bool),
        ],
        result: Some(S32),
        interface: Interface::Lookup,
    },
    Host {
        name: "probe-reachable",
        params: &[
            ("length", S32),
            ("destination-low", U64),
            ("destination-high", U64),
            ("destination-scope", S32),
            ("has-source", Bool),
            ("source-low", U64),
            ("source-high", U64),
            ("source-scope", S32),
            ("ttl", S32),
            ("timeout-millis", S32),
        ],
        result: Some(S32),
        interface: Interface::Reachability,
    },
    Host {
        name: "interfaces-start",
        params: &[("ipv4-only", Bool)],
        result: Some(S32),
        interface: Interface::Interfaces,
    },
    Host {
        name: "interfaces-word",
        params: &[("offset", S32)],
        result: Some(U64),
        interface: Interface::Interfaces,
    },
    Host {
        name: "interface-property",
        params: &[("index", S32), ("kind", S32)],
        result: Some(S32),
        interface: Interface::Properties,
    },
    Host {
        name: "ephemeral-port-bound",
        params: &[("upper", Bool)],
        result: Some(S32),
        interface: Interface::PortRange,
    },
    Host {
        name: "fallback-domain-start",
        params: &[("compact", Bool)],
        result: Some(S32),
        interface: Interface::DnsConfiguration,
    },
    Host {
        name: "proxy-available",
        params: &[],
        result: Some(Bool),
        interface: Interface::SystemProxy,
    },
    Host {
        name: "proxy-resolve",
        params: &[("protocol", S32), ("compact", Bool)],
        result: Some(U64),
        interface: Interface::SystemProxy,
    },
    Host {
        name: "udp-open",
        params: &[("ipv6", Bool)],
        result: Some(S32),
        interface: Interface::Datagram,
    },
    Host {
        name: "udp-endpoint",
        params: &[
            ("descriptor", S32),
            ("family", S32),
            ("low", U64),
            ("high", U64),
            ("scope", S32),
            ("port", S32),
            ("connect", Bool),
        ],
        result: Some(S32),
        interface: Interface::Datagram,
    },
    Host {
        name: "udp-address",
        params: &[("descriptor", S32), ("remote", Bool), ("part", S32)],
        result: Some(U64),
        interface: Interface::Datagram,
    },
    Host {
        name: "udp-disconnect",
        params: &[("descriptor", S32)],
        result: Some(S32),
        interface: Interface::Datagram,
    },
    Host {
        name: "udp-blocking",
        params: &[("descriptor", S32), ("blocking", Bool)],
        result: Some(S32),
        interface: Interface::Datagram,
    },
    Host {
        name: "udp-close",
        params: &[("descriptor", S32)],
        result: Some(S32),
        interface: Interface::Datagram,
    },
    Host {
        name: "udp-receive",
        params: &[
            ("descriptor", S32),
            ("buffer", S64),
            ("length", S32),
            ("sender", S64),
            ("connected", Bool),
        ],
        result: Some(S32),
        interface: Interface::Datagram,
    },
    Host {
        name: "udp-send",
        params: &[
            ("descriptor", S32),
            ("buffer", S64),
            ("length", S32),
            ("target", S64),
            ("target-length", S32),
        ],
        result: Some(S32),
        interface: Interface::Datagram,
    },
    Host {
        name: "udp-pre-close",
        params: &[("descriptor", S32)],
        result: Some(S32),
        interface: Interface::DatagramDispatch,
    },
    Host {
        name: "udp-duplicate",
        params: &[("source", S32), ("destination", S32)],
        result: Some(S32),
        interface: Interface::DatagramDispatch,
    },
    Host {
        name: "udp-can-block",
        params: &[("descriptor", S32)],
        result: Some(Bool),
        interface: Interface::DatagramDispatch,
    },
    Host {
        name: "udp-read",
        params: &[
            ("descriptor", S32),
            ("buffer", S64),
            ("length", S32),
            ("sender", S64),
            ("connected", Bool),
            ("vectored", Bool),
            ("wait", Bool),
        ],
        result: Some(S32),
        interface: Interface::DatagramDispatch,
    },
    Host {
        name: "udp-write",
        params: &[
            ("descriptor", S32),
            ("buffer", S64),
            ("length", S32),
            ("target", S64),
            ("target-length", S32),
            ("vectored", Bool),
            ("wait", Bool),
        ],
        result: Some(S32),
        interface: Interface::DatagramDispatch,
    },
    Host {
        name: "selector-create",
        params: &[("event", Bool)],
        result: Some(S32),
        interface: Interface::Selector,
    },
    Host {
        name: "selector-control",
        params: &[
            ("poller", S32),
            ("opcode", S32),
            ("descriptor", S32),
            ("events", S32),
        ],
        result: Some(S32),
        interface: Interface::Selector,
    },
    Host {
        name: "selector-wait",
        params: &[
            ("poller", S32),
            ("address", S64),
            ("capacity", S32),
            ("timeout-millis", S32),
        ],
        result: Some(S32),
        interface: Interface::Selector,
    },
    Host {
        name: "event-set",
        params: &[("descriptor", S32)],
        result: Some(S32),
        interface: Interface::Selector,
    },
    Host {
        name: "event-drain",
        params: &[("descriptor", S32)],
        result: Some(S32),
        interface: Interface::Selector,
    },
    Host {
        name: "pipe-open",
        params: &[("blocking", Bool)],
        result: Some(S64),
        interface: Interface::Pipe,
    },
    Host {
        name: "pipe-write-one",
        params: &[("descriptor", S32), ("byte", S32), ("wait", Bool)],
        result: Some(S32),
        interface: Interface::Pipe,
    },
    Host {
        name: "pipe-drain-one",
        params: &[("descriptor", S32), ("wait", Bool)],
        result: Some(S32),
        interface: Interface::Pipe,
    },
    Host {
        name: "inherited-open-null",
        params: &[],
        result: Some(S32),
        interface: Interface::Inherited,
    },
    Host {
        name: "inherited-dup",
        params: &[("descriptor", S32)],
        result: Some(S32),
        interface: Interface::Inherited,
    },
    Host {
        name: "inherited-dup2",
        params: &[("source", S32), ("target", S32)],
        result: Some(S32),
        interface: Interface::Inherited,
    },
    Host {
        name: "inherited-close",
        params: &[("descriptor", S32)],
        result: Some(S32),
        interface: Interface::Inherited,
    },
    Host {
        name: "inherited-property",
        params: &[("descriptor", S32), ("property", S32)],
        result: Some(S32),
        interface: Interface::Inherited,
    },
    Host {
        name: "inherited-peer-part",
        params: &[("descriptor", S32), ("part", S32)],
        result: Some(U64),
        interface: Interface::Inherited,
    },
    Host {
        name: "inherited-unix-part",
        params: &[("descriptor", S32), ("offset", S32)],
        result: Some(S32),
        interface: Interface::Inherited,
    },
    Host {
        name: "socket-open",
        params: &[("ipv6", Bool), ("stream", Bool)],
        result: Some(S32),
        interface: Interface::Tcp,
    },
    Host {
        name: "socket-endpoint",
        params: &[
            ("descriptor", S32),
            ("family", S32),
            ("low", U64),
            ("high", U64),
            ("scope", S32),
            ("port", S32),
            ("connect", Bool),
            ("wait", Bool),
        ],
        result: Some(S32),
        interface: Interface::Tcp,
    },
    Host {
        name: "tcp-listen",
        params: &[("descriptor", S32), ("backlog", S32)],
        result: Some(S32),
        interface: Interface::Tcp,
    },
    Host {
        name: "tcp-accept",
        params: &[("descriptor", S32), ("wait", Bool)],
        result: Some(S32),
        interface: Interface::Tcp,
    },
    Host {
        name: "tcp-connect-ready",
        params: &[("descriptor", S32), ("timeout", S64)],
        result: Some(S32),
        interface: Interface::Tcp,
    },
    Host {
        name: "tcp-shutdown",
        params: &[("descriptor", S32), ("direction", S32)],
        result: Some(S32),
        interface: Interface::Tcp,
    },
    Host {
        name: "socket-option",
        params: &[
            ("descriptor", S32),
            ("level", S32),
            ("option", S32),
            ("convert", Bool),
            ("set", Bool),
            ("value", S32),
        ],
        result: Some(S64),
        interface: Interface::SocketOptions,
    },
    Host {
        name: "socket-poll",
        params: &[("descriptor", S32), ("events", S32), ("timeout", S64)],
        result: Some(S32),
        interface: Interface::SocketOptions,
    },
    Host {
        name: "socket-available",
        params: &[("descriptor", S32)],
        result: Some(S32),
        interface: Interface::SocketOptions,
    },
    Host {
        name: "socket-open-configured",
        params: &[("ipv6", Bool), ("stream", Bool), ("reuse", Bool)],
        result: Some(S32),
        interface: Interface::NativeTcp,
    },
    Host {
        name: "tcp-urgent",
        params: &[("descriptor", S32), ("data", S32)],
        result: Some(S32),
        interface: Interface::NativeTcp,
    },
    Host {
        name: "socket-open-ip",
        params: &[("ipv6", Bool), ("stream", Bool), ("reuse", Bool)],
        result: Some(S32),
        interface: Interface::Multicast,
    },
    Host {
        name: "socket-capability",
        params: &[("kind", S32)],
        result: Some(Bool),
        interface: Interface::Multicast,
    },
    Host {
        name: "multicast-ipv4",
        params: &[
            ("descriptor", S32),
            ("interface-address", S32),
            ("group", S32),
            ("source", S32),
            ("filter", Bool),
            ("enable", Bool),
        ],
        result: Some(S32),
        interface: Interface::Multicast,
    },
    Host {
        name: "multicast-ipv6",
        params: &[
            ("descriptor", S32),
            ("interface-index", S32),
            ("group-low", U64),
            ("group-high", U64),
            ("source-low", U64),
            ("source-high", U64),
            ("has-source", Bool),
            ("filter", Bool),
            ("enable", Bool),
        ],
        result: Some(S32),
        interface: Interface::Multicast,
    },
    Host {
        name: "multicast-interface",
        params: &[
            ("descriptor", S32),
            ("ipv6", Bool),
            ("set", Bool),
            ("value", S32),
        ],
        result: Some(S64),
        interface: Interface::Multicast,
    },
    Host {
        name: "poll-fds",
        params: &[("address", S64), ("count", S32), ("timeout", S32)],
        result: Some(S32),
        interface: Interface::Multicast,
    },
    Host {
        name: "unix-sockets-supported",
        params: &[],
        result: Some(Bool),
        interface: Interface::UnixDomain,
    },
    Host {
        name: "unix-socket-open",
        params: &[],
        result: Some(S32),
        interface: Interface::UnixDomain,
    },
    Host {
        name: "unix-socket-endpoint",
        params: &[
            ("descriptor", S32),
            ("address", S64),
            ("length", S32),
            ("connect", Bool),
            ("wait", Bool),
        ],
        result: Some(S32),
        interface: Interface::UnixDomain,
    },
    Host {
        name: "unix-socket-accept",
        params: &[("descriptor", S32), ("wait", Bool)],
        result: Some(S32),
        interface: Interface::UnixDomain,
    },
    Host {
        name: "unix-socket-address",
        params: &[("descriptor", S32), ("peer", Bool), ("offset", S32)],
        result: Some(S32),
        interface: Interface::UnixDomain,
    },
];

pub(super) fn component_instance(builder: &mut ComponentBuilder, revision: Interface) -> u32 {
    let mut interface = InstanceType::new();
    let hosts = HOSTS.iter().filter(|host| host.interface <= revision);
    for (i, host) in hosts.clone().enumerate() {
        interface
            .ty()
            .function()
            .params(host.params.iter().copied())
            .result(host.result.map(Into::into));
        interface.export(host.name, ComponentTypeRef::Func(i as u32));
    }
    let ty = builder.type_instance(None, &interface);
    let name = match revision {
        Interface::IpSupport => INTERFACE,
        Interface::Hostname => HOSTNAME_INTERFACE,
        Interface::Lookup => LOOKUP_INTERFACE,
        Interface::Reachability => REACHABILITY_INTERFACE,
        Interface::Interfaces => INTERFACES_INTERFACE,
        Interface::Properties => INTERFACE_PROPERTIES,
        Interface::PortRange => PORT_RANGE_INTERFACE,
        Interface::DnsConfiguration => DNS_CONFIGURATION_INTERFACE,
        Interface::SystemProxy => SYSTEM_PROXY_INTERFACE,
        Interface::Datagram => DATAGRAM_INTERFACE,
        Interface::DatagramDispatch => DATAGRAM_DISPATCH_INTERFACE,
        Interface::Selector => SELECTOR_INTERFACE,
        Interface::Pipe => PIPE_INTERFACE,
        Interface::Inherited => INHERITED_INTERFACE,
        Interface::Tcp => TCP_INTERFACE,
        Interface::SocketOptions => SOCKET_OPTIONS_INTERFACE,
        Interface::NativeTcp => NATIVE_TCP_INTERFACE,
        Interface::Multicast => MULTICAST_INTERFACE,
        Interface::UnixDomain => UNIX_DOMAIN_INTERFACE,
    };
    let import = builder.import(name, ComponentTypeRef::Instance(ty));
    let exports = hosts
        .map(|host| {
            let name = host.name;
            let call = builder.alias_export(import, name, ComponentExportKind::Func);
            (name, ExportKind::Func, builder.lower_func(None, call, []))
        })
        .collect::<Vec<_>>();
    builder.core_instantiate_exports(None, exports)
}

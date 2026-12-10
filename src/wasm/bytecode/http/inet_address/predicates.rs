//! Classify the existing IPv4 and IPv6 address bytes inside the guest.

use super::*;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Predicate {
    AnyLocal,
    Loopback,
    LinkLocal,
    SiteLocal,
    Multicast,
    GlobalMulticast,
    NodeMulticast,
    LinkMulticast,
    SiteMulticast,
    OrganizationMulticast,
    Ipv4Compatible,
}

impl Predicate {
    pub(super) fn emit(
        self,
        class: u32,
        family: Class,
        bytes: u32,
        code: &mut Vec<W<'static>>,
    ) -> Vec<ValType> {
        if family == InetAddress || (family == Inet4Address && matches!(self, Self::NodeMulticast))
        {
            code.push(W::I32Const(0));
            return Vec::new();
        }
        code.extend(get(class, layout::INET_ADDRESS_BYTES, 0));
        code.push(W::LocalSet(1));
        if family == Inet6Address {
            self.ipv6(bytes, code);
            vec![PAYLOAD]
        } else {
            self.ipv4(bytes, code);
            vec![PAYLOAD, ValType::I32]
        }
    }

    fn ipv4(self, bytes: u32, code: &mut Vec<W<'static>>) {
        values::ipv4_word(bytes, code);
        code.push(W::LocalSet(2));
        match self {
            Self::AnyLocal => ipv4_prefix(u32::MAX, 0, code),
            Self::Loopback => ipv4_prefix(0xff00_0000, 0x7f00_0000, code),
            Self::LinkLocal => ipv4_prefix(0xffff_0000, 0xa9fe_0000, code),
            Self::SiteLocal => {
                ipv4_prefix(0xff00_0000, 0x0a00_0000, code);
                ipv4_prefix(0xfff0_0000, 0xac10_0000, code);
                code.push(W::I32Or);
                ipv4_prefix(0xffff_0000, 0xc0a8_0000, code);
                code.push(W::I32Or);
            }
            Self::Multicast => ipv4_prefix(0xf000_0000, 0xe000_0000, code),
            Self::GlobalMulticast => code.extend([
                W::LocalGet(2),
                W::I32Const(0xe000_0100u32 as i32),
                W::I32Sub,
                W::I32Const((0xeeff_ffffu32 - 0xe000_0100) as i32),
                W::I32LeU,
            ]),
            Self::LinkMulticast => ipv4_prefix(0xffff_ff00, 0xe000_0000, code),
            Self::SiteMulticast => ipv4_prefix(0xffff_0000, 0xefff_0000, code),
            Self::OrganizationMulticast => ipv4_prefix(0xfffc_0000, 0xefc0_0000, code),
            Self::NodeMulticast | Self::Ipv4Compatible => unreachable!(),
        }
    }

    fn ipv6(self, bytes: u32, code: &mut Vec<W<'static>>) {
        match self {
            Self::AnyLocal => ipv6_zero_prefix(16, bytes, code),
            Self::Loopback => {
                ipv6_zero_prefix(15, bytes, code);
                byte_equals(15, 0xff, 1, bytes, code);
                code.push(W::I32And);
            }
            Self::Ipv4Compatible => ipv6_zero_prefix(12, bytes, code),
            Self::Multicast => byte_equals(0, 0xff, 0xff, bytes, code),
            Self::LinkLocal | Self::SiteLocal => {
                byte_equals(0, 0xff, 0xfe, bytes, code);
                let prefix = if matches!(self, Self::LinkLocal) {
                    0x80
                } else {
                    0xc0
                };
                byte_equals(1, 0xc0, prefix, bytes, code);
                code.push(W::I32And);
            }
            Self::GlobalMulticast
            | Self::NodeMulticast
            | Self::LinkMulticast
            | Self::SiteMulticast
            | Self::OrganizationMulticast => {
                let scope = match self {
                    Self::GlobalMulticast => 14,
                    Self::NodeMulticast => 1,
                    Self::LinkMulticast => 2,
                    Self::SiteMulticast => 5,
                    Self::OrganizationMulticast => 8,
                    _ => unreachable!(),
                };
                byte_equals(0, 0xff, 0xff, bytes, code);
                byte_equals(1, 0x0f, scope, bytes, code);
                code.push(W::I32And);
            }
        }
    }
}

fn byte(index: i32, bytes: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(1),
        cast(bytes),
        W::I32Const(index),
        W::ArrayGetU(bytes),
    ]);
}

fn byte_equals(index: i32, mask: i32, value: i32, bytes: u32, code: &mut Vec<W<'static>>) {
    byte(index, bytes, code);
    if mask != 0xff {
        code.extend([W::I32Const(mask), W::I32And]);
    }
    code.extend([W::I32Const(value), W::I32Eq]);
}

fn ipv4_prefix(mask: u32, prefix: u32, code: &mut Vec<W<'static>>) {
    code.push(W::LocalGet(2));
    if mask != u32::MAX {
        code.extend([W::I32Const(mask as i32), W::I32And]);
    }
    code.extend([W::I32Const(prefix as i32), W::I32Eq]);
}

fn ipv6_zero_prefix(length: i32, bytes: u32, code: &mut Vec<W<'static>>) {
    byte(0, bytes, code);
    for index in 1..length {
        byte(index, bytes, code);
        code.push(W::I32Or);
    }
    code.push(W::I32Eqz);
}

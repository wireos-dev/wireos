//! Which addresses may be reached: public ones only. An app that could
//! reach the loopback, the machine's network, or a cloud's metadata
//! service would reach what the server can, past every sandbox.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Whether `address` is a public unicast address of the internet.
pub fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => is_public_v6(v6),
    }
}

fn is_public_v4(address: Ipv4Addr) -> bool {
    let [a, b, c, _] = address.octets();
    !(a == 0                                   // "this network"
        || a == 10                             // RFC 1918
        || a == 127                            // loopback
        || (a == 100 && (64..128).contains(&b)) // CGNAT, RFC 6598
        || (a == 169 && b == 254)              // link-local, and metadata services
        || (a == 172 && (16..32).contains(&b)) // RFC 1918
        || (a == 192 && b == 0 && c == 0)      // IETF protocol assignments
        || (a == 192 && b == 0 && c == 2)      // documentation
        || (a == 192 && b == 88 && c == 99)    // 6to4 relay anycast
        || (a == 192 && b == 168)              // RFC 1918
        || (a == 198 && (b == 18 || b == 19))  // benchmarking
        || (a == 198 && b == 51 && c == 100)   // documentation
        || (a == 203 && b == 0 && c == 113)    // documentation
        || a >= 224) // multicast, reserved, and broadcast
}

fn is_public_v6(address: Ipv6Addr) -> bool {
    if let Some(v4) = embedded_v4(address) {
        return is_public_v4(v4);
    }
    let [first, second, third, ..] = address.segments();
    !(first & 0xff00 == 0x0000       // reserved by the IETF, with :: and ::1
        || (first == 0x64 && second == 0xff9b && third == 1) // local-use NAT64, RFC 8215
        || first & 0xfe00 == 0xfc00  // unique local
        || first & 0xffc0 == 0xfe80  // link-local
        || first & 0xffc0 == 0xfec0  // site-local, deprecated
        || first & 0xff00 == 0xff00  // multicast
        || (first == 0x2001 && second == 0x0db8) // documentation
        || first == 0x0100) // discard-only
}

/// The IPv4 address that `address` carries, if it is one of the forms
/// that do: mapped, compatible, NAT64, or 6to4. Each reaches that IPv4
/// address, and is judged as it.
fn embedded_v4(address: Ipv6Addr) -> Option<Ipv4Addr> {
    let s = address.segments();
    let low = |hi: u16, lo: u16| Ipv4Addr::from(u32::from(hi) << 16 | u32::from(lo));
    match s {
        [0, 0, 0, 0, 0, 0xffff, hi, lo] => Some(low(hi, lo)),
        [0, 0, 0, 0, 0, 0, hi, lo] => Some(low(hi, lo)),
        [0x64, 0xff9b, 0, 0, 0, 0, hi, lo] => Some(low(hi, lo)),
        [0x2002, hi, lo, ..] => Some(low(hi, lo)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn public(text: &str) -> bool {
        is_public(text.parse().unwrap())
    }

    #[test]
    fn private_loopback_link_local_cgnat_and_metadata_addresses_are_refused() {
        for text in [
            "127.0.0.1",
            "127.255.0.9",
            "0.0.0.0",
            "10.1.2.3",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "100.127.255.255",
            "224.0.0.1",
            "255.255.255.255",
            "::1",
            "::",
            "fd00::1",
            "fe80::1",
            "ff02::1",
            "::ffff:127.0.0.1",
            "::ffff:169.254.169.254",
            "64:ff9b::a00:1",
            "2002:c0a8:0101::1",
            "2001:db8::1",
        ] {
            assert!(!public(text), "{text} is not public");
        }
    }

    #[test]
    fn public_addresses_are_allowed() {
        for text in [
            "8.8.8.8",
            "1.1.1.1",
            "172.32.0.1",
            "100.128.0.1",
            "192.169.0.1",
            "2606:4700::1111",
            "::ffff:8.8.8.8",
        ] {
            assert!(public(text), "{text} is public");
        }
    }

    /// The rest of `::/8` is reserved, and the NAT64 prefix that a network
    /// may choose for itself translates to whatever IPv4 address that
    /// network routes, its own private ones included.
    #[test]
    fn reserved_and_local_translation_forms_of_ipv6_are_refused() {
        for text in [
            "::2",
            "::ffff:0:a00:1",
            "::a00:1",
            "1::1",
            "64:ff9b:1::a00:1",
            "64:ff9b:1:ffff::8.8.8.8",
        ] {
            assert!(!public(text), "{text} is not public");
        }
        // The NAT64 prefix that is well known carries its address plainly.
        assert!(public("64:ff9b::808:808"));
        assert!(!public("64:ff9b::7f00:1"));
    }
}

use crate::*;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

pub const TOOL: Tool = Tool {
    id: "subnet",
    pack: "ops",
    category: Category::Ops,
    name: t("Ağ hesaplayıcı", "Subnet calculator"),
    summary: t(
        "CIDR aralığını, maskeyi ve kullanılabilir adresleri verir (IPv4 ve IPv6).",
        "Range, mask and usable hosts for a CIDR block (IPv4 and IPv6).",
    ),
    keywords: "cidr ip subnet alt ağ mask ipv4 ipv6 network netmask vlan",
    input: Some(Input { label: t("Adres / önek", "Address / prefix"), example: same("192.168.1.42/26") }),
    params: &[],
    run,
};

fn run(c: &Ctx) -> Res {
    let bad = c.t("Örnek: 192.168.1.0/24 ya da 2001:db8::/48", "Try 192.168.1.0/24 or 2001:db8::/48");
    let s = c.input.trim();
    let (ip, prefix) = s.split_once('/').map_or((s, None), |(a, b)| (a.trim(), Some(b.trim())));
    let ip: IpAddr = ip.parse().map_err(|_| bad)?;
    let bits = if ip.is_ipv4() { 32 } else { 128 };
    let prefix: u32 = match prefix {
        None => bits,
        // 255.255.255.0 yazımı da kabul edilir.
        Some(p) => match p.parse::<Ipv4Addr>() {
            Ok(m) if ip.is_ipv4() && u32::from(m).leading_ones() + u32::from(m).trailing_zeros() >= 32 => {
                u32::from(m).leading_ones()
            }
            _ => p.parse().ok().filter(|p| *p <= bits).ok_or(bad)?,
        },
    };
    let n = match ip {
        IpAddr::V4(a) => u128::from(u32::from(a)),
        IpAddr::V6(a) => a.into(),
    };
    let show = |n: u128| {
        if bits == 32 { Ipv4Addr::from(n as u32).to_string() } else { Ipv6Addr::from(n).to_string() }
    };
    let host = if prefix == 0 && bits == 128 { u128::MAX } else { (1u128 << (bits - prefix)) - 1 };
    let (first, last) = (n & !host, n | host);
    let mut rows = vec![(c.t("Ağ", "Network").into(), format!("{}/{prefix}", show(first)))];
    if bits == 32 {
        let mask = !host as u32;
        rows.push((c.t("Maske", "Netmask").into(), Ipv4Addr::from(mask).to_string()));
        rows.push((c.t("Ters maske", "Wildcard").into(), Ipv4Addr::from(!mask).to_string()));
        // /31 ve /32'de ağ ve yayın adresi ayrılmaz (RFC 3021).
        if prefix < 31 {
            rows.push((c.t("Yayın adresi", "Broadcast").into(), show(last)));
            rows.push((
                c.t("Kullanılabilir", "Usable").into(),
                format!("{} – {}", show(first + 1), show(last - 1)),
            ));
            rows.push((c.t("Cihaz sayısı", "Hosts").into(), (host - 1).to_string()));
        } else {
            rows.push((c.t("Cihaz sayısı", "Hosts").into(), (host + 1).to_string()));
        }
    } else {
        rows.push((c.t("Aralık", "Range").into(), format!("{} – {}", show(first), show(last))));
        rows.push((c.t("Adres sayısı", "Addresses").into(), format!("2^{}", bits - prefix)));
    }
    let kind = match ip {
        IpAddr::V4(a) if a.is_loopback() => c.t("bu makine (loopback)", "loopback"),
        IpAddr::V4(a) if a.is_private() => c.t("özel ağ", "private"),
        IpAddr::V4(a) if a.is_link_local() => c.t("bağlantı yerel", "link-local"),
        IpAddr::V4(a) if a.octets()[0] == 100 && a.octets()[1] & 0xC0 == 64 => {
            c.t("operatör NAT'ı (CGNAT)", "carrier NAT (CGNAT)")
        }
        IpAddr::V6(a) if a.is_loopback() => c.t("bu makine (loopback)", "loopback"),
        IpAddr::V6(a) if a.is_unique_local() => c.t("özel ağ (ULA)", "private (ULA)"),
        IpAddr::V6(a) if a.is_unicast_link_local() => c.t("bağlantı yerel", "link-local"),
        IpAddr::V4(a) if a.is_documentation() => c.t("belge örneği", "documentation"),
        _ if ip.is_multicast() => c.t("çoklu yayın", "multicast"),
        _ => c.t("genel internet", "public internet"),
    };
    rows.push((c.t("Tür", "Kind").into(), kind.into()));
    Ok(Output::pairs("", rows))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculates() {
        let go = |s: &str| TOOL.run(s, &Params::new(), &Env::default()).map(|o| o.text);
        let o = go("192.168.1.42/26").unwrap();
        assert!(
            o.contains("192.168.1.0/26")
                && o.contains("192.168.1.1 – 192.168.1.62")
                && o.contains("Hosts: 62"),
            "{o}"
        );
        assert!(go("10.0.0.1/255.255.0.0").unwrap().contains("10.0.0.0/16"));
        for ok in ["0.0.0.0/0", "::/0", "1.1.1.1", "10.0.0.0/31", "2001:db8::1/48", "::1/128"] {
            go(ok).unwrap();
        }
        for bad in ["", "1.2.3", "1.1.1.1/33", "::/129", "1.1.1.1/255.0.255.0"] {
            assert!(go(bad).is_err(), "{bad}");
        }
    }
}
